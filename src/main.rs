use clap::{Parser, ValueEnum};
use rand::seq::SliceRandom;
use realfft::RealFftPlanner;
use rustfft::num_complex::Complex;
use std::fs;
use std::path::PathBuf;

/// Generate "Cocktail Party" babble noise from a corpus of speech using STFT aggregation
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Duration of the output audio in milliseconds
    #[arg(short, long)]
    duration: u64,

    /// Language to use for the babble
    #[arg(short, long, value_enum)]
    language: Language,

    /// Path to the root directory containing the corpus datasets
    #[arg(short, long, default_value = "./corpus")]
    corpus_dir: PathBuf,

    /// Output WAV file path
    #[arg(short, long, default_value = "cocktail.wav")]
    output: PathBuf,

    /// Number of distinct overlapping voices to simulate
    #[arg(short, long, default_value_t = 15)]
    voices: usize,
}

#[derive(ValueEnum, Clone, Debug, PartialEq)]
enum Language {
    English, French, Spanish, Italian, German, Polish, Hungarian,
    Arabic, Russian, Chinese, Japanese, Korean, Swahili,
}

impl Language {
    fn folder_name(&self) -> &'static str {
        match self {
            Language::English => "english",
            Language::French => "french",
            Language::Spanish => "spanish",
            Language::Italian => "italian",
            Language::German => "german",
            Language::Polish => "polish",
            Language::Hungarian => "hungarian",
            Language::Arabic => "arabic",
            Language::Russian => "russian",
            Language::Chinese => "chinese",
            Language::Japanese => "japanese",
            Language::Korean => "korean",
            Language::Swahili => "swahili",
        }
    }
}

fn main() {
    let args = Args::parse();

    let lang_dir = args.corpus_dir.join(args.language.folder_name());
    if !lang_dir.exists() || !lang_dir.is_dir() {
        eprintln!("Error: Corpus directory not found at {:?}", lang_dir);
        eprintln!("Please ensure you have populated the corpus directory with 8kHz mono WAV files.");
        std::process::exit(1);
    }

    let mut available_files: Vec<PathBuf> = fs::read_dir(&lang_dir)
        .expect("Failed to read corpus directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("wav"))
        .collect();

    if available_files.is_empty() {
        eprintln!("Error: No WAV files found in {:?}", lang_dir);
        std::process::exit(1);
    }

    let sample_rate = 8000;
    let target_samples = ((args.duration as f64 / 1000.0) * sample_rate as f64).ceil() as usize;

    let mut rng = rand::thread_rng();

    // Stage 1: Pre-generate independent time-series for all voices to feed the STFT pipeline
    println!("Ingesting audio to generate {} distinct voice streams...", args.voices);
    let mut voice_streams = vec![vec![0.0f32; target_samples]; args.voices];

    for voice_idx in 0..args.voices {
        let mut current_sample = 0;
        available_files.shuffle(&mut rng);
        let mut file_iter = available_files.iter().cycle();

        while current_sample < target_samples {
            let file_path = file_iter.next().unwrap();
            let mut reader = match hound::WavReader::open(file_path) {
                Ok(r) => r,
                Err(_) => continue, 
            };

            for sample_result in reader.samples::<i16>() {
                if current_sample >= target_samples {
                    break;
                }
                if let Ok(sample) = sample_result {
                    voice_streams[voice_idx][current_sample] = sample as f32 / std::i16::MAX as f32;
                    current_sample += 1;
                }
            }
        }
    }

    // Stage 2: Frequency domain aggregation (STFT -> Aggregate -> ISTFT)
    println!("Computing STFT, aggregating spectra, and processing Inverse STFT...");
    
    let window_size = 256; // 32ms at 8kHz
    let hop_size = 128;    // 50% overlap for constant overlap-add (COLA) compliance
    let num_frames = (target_samples + hop_size - 1) / hop_size;
    
    // Output buffer includes padding for the final window
    let mut output_buffer = vec![0.0f32; num_frames * hop_size + window_size];

    let mut planner = RealFftPlanner::<f32>::new();
    let r2c = planner.plan_fft_forward(window_size);
    let c2r = planner.plan_fft_inverse(window_size);

    // Periodic Hann Window
    let hann_window: Vec<f32> = (0..window_size)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * (i as f32) / (window_size as f32)).cos()))
        .collect();

    for frame in 0..num_frames {
        let start = frame * hop_size;
        let mut mixed_spectrum = vec![Complex::new(0.0, 0.0); window_size / 2 + 1];

        // 1 & 2: Calculate STFT for each voice frame and aggregate
        for voice_idx in 0..args.voices {
            let mut time_window = vec![0.0f32; window_size];
            for i in 0..window_size {
                if start + i < target_samples {
                    time_window[i] = voice_streams[voice_idx][start + i] * hann_window[i];
                }
            }

            let mut spectrum = vec![Complex::new(0.0, 0.0); window_size / 2 + 1];
            r2c.process(&mut time_window, &mut spectrum).expect("Forward FFT failed");

            for (m, s) in mixed_spectrum.iter_mut().zip(spectrum.iter()) {
                *m += s;
            }
        }

        // 3: Compute Inverse STFT of the aggregated spectrum
        let mut out_time = vec![0.0f32; window_size];
        
        // Note: realfft mutates the input spectrum during inverse transform
        c2r.process(&mut mixed_spectrum, &mut out_time).expect("Inverse FFT failed");

        // Overlap-Add back into the time domain buffer
        for i in 0..window_size {
            if start + i < output_buffer.len() {
                // The IFFT scales values by window_size; divide to normalize
                output_buffer[start + i] += out_time[i] / (window_size as f32);
            }
        }
    }

    // Stage 3: Normalize and Write to WAV
    let max_amplitude = output_buffer.iter().take(target_samples).fold(0.0f32, |max, &val| max.max(val.abs()));
    let scale_factor = if max_amplitude > 1.0 { 1.0 / max_amplitude } else { 1.0 };

    println!("Writing 16-bit PCM output to {:?}...", args.output);

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: sample_rate as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer = hound::WavWriter::create(&args.output, spec).expect("Failed to create output WAV file");

    for &sample in output_buffer.iter().take(target_samples) {
        let scaled_sample = sample * scale_factor;
        let out_sample = (scaled_sample * std::i16::MAX as f32) as i16;
        writer.write_sample(out_sample).expect("Failed to write sample");
    }

    writer.finalize().expect("Failed to finalize WAV file");
    println!("Done!");
}
