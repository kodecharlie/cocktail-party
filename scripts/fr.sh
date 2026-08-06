set -e
count=0
for f in sps-corpus-4.0-2026-06-12-fr/audios/*.mp3; do 
  infile=`basename $f`
  outfile=${infile%.mp3}.wav
  ffmpeg -i "$f" -acodec pcm_s16le -ac 1 -ar 8000 $outfile
  count=$(( count + 1 ))
  if [[ count -ge 20 ]]; then
    break
  fi
done
