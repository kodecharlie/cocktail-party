# cocktail-party
This package encodes a simple mixer in Rust that creates a cocktail-party effect for some language.  The output is 16-bit, mono-channel with a sampling rate of 8kHz.

# Execution
Out of the box, you should be able to mix French voices like this:
```
cargo run --release -- --duration 15000 --language french --output french_cocktail.wav
```
The reference audio recordings in French for said mixing is located under `corpus/french`.  This suite of recordings was extracted from the corpus *sps-corpus-4.0-2026-06-12* of the Mozilla Common Voice *Spontaneous Speech* dataset for French [Français - `fr`].  For any language other than French, you will need to download suitable recordings, convert them to WAV format, and place them under `corpus/LANGUAGE`, where `LANGUAGE` should be recognized by the Rust logic under `src/main.rs`.

# Mozilla Data Collective:  Speech Corpora
If you are looking for a candidate suite of recordings for creating a cocktail-party effect, consider speech recordings in the *Speech Corpora* maintained by the [Mozilla Data Collective](https://mozilladatacollective.com).

## Converting MP3 files to WAV
You can use the `ffmpeg` utility to convert MP3 files to WAV format.  For example:
```
mkdir -p wav_8k
for f in *.mp3; do 
  ffmpeg -i "$f" -acodec pcm_s16le -ac 1 -ar 8000 "wav_8k/${f%.mp3}.wav"
done
```
See `scripts/fr.sh`, where I used `ffmpeg` to create the French recordings packaged with this repo.