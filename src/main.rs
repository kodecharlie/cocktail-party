use clap::{Parser, ValueEnum};
use hound::{WavReader, WavSpec, WavWriter};
use rand::seq::SliceRandom;
use std::fs;
use std::path::PathBuf;

/// Generate "Cocktail Party" babble noise from a corpus of speech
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let lang_dir = args.corpus_dir.join(args.language.folder_name());
    if !lang_dir.exists() || !lang_dir.is_dir() {
        eprintln!("Error: Corpus directory not found at {:?}", lang_dir);
        eprintln!("Please ensure you have populated the corpus directory with 8kHz mono WAV files.");
        std::process::exit(1);
    }

    // Collect all .wav files in the language directory
    let mut available_files: Vec<PathBuf> = fs::read_dir(&lang_dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("wav"))
        .collect();

    if available_files.is_empty() {
        eprintln!("Error: No WAV files found in {:?}", lang_dir);
        std::process::exit(1);
    }

    // 8 kHz sample rate
    let sample_rate = 8000;
    let target_samples = ((args.duration as f64 / 1000.0) * sample_rate as f64).ceil() as usize;

    // Use an f32 buffer to accumulate audio data without clipping/overflowing during mixing
    let mut mix_buffer = vec![0.0f32; target_samples];
    let mut rng = rand::thread_rng();

    println!("Mixing {} voices for {} ms...", args.voices, args.duration);

    for voice_idx in 0..args.voices {
        let mut current_sample = 0;
        
        // Shuffle files for this specific voice layer
        available_files.shuffle(&mut rng);
        let mut file_iter = available_files.iter().cycle();

        while current_sample < target_samples {
            let file_path = file_iter.next().unwrap();
            
            let mut reader = match WavReader::open(file_path) {
                Ok(r) => r,
                Err(_) => continue, // Skip unreadable files
            };

            // Read samples and add them to the mix
            for sample_result in reader.samples::<i16>() {
                if current_sample >= target_samples {
                    break;
                }
                if let Ok(sample_val) = sample_result {
                    mix_buffer[current_sample] += sample_val as f32;
                    current_sample += 1;
                }
            }
        }
        println!(" - Voice {} added.", voice_idx + 1);
    }

    println!("Normalizing and writing to {:?}...", args.output);

    // Peak normalization to ensure the mixed float data safely fits back into a 16-bit integer
    let max_amplitude = mix_buffer.iter().cloned().fold(0.0f32, f32::max);
    let scale_factor = if max_amplitude > 0.0 {
        (i16::MAX as f32) / max_amplitude
    } else {
        1.0
    };

    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer = WavWriter::create(&args.output, spec)?;

    for sample_f32 in mix_buffer {
        let normalized = sample_f32 * scale_factor;
        writer.write_sample(normalized as i16)?;
    }

    writer.finalize()?;
    println!("Done! Output saved to {:?}", args.output);

    Ok(())
}
