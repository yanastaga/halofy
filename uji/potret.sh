#!/bin/bash
# Menjalankan Halofy versi uji dengan Spotify tiruan, lalu memotret tampilannya ke folder foto/.
set -u
cd "$(dirname "$0")/.."
akar=$PWD
cargo build --locked --profile coba --features uji || exit 1
MASUK=1 node uji/tiruan.js & 
server=$!
mkdir -p foto
export LIRIK_API=http://127.0.0.1:8992/ HALO_UJI_SUARA=2 HALO_UJI_PULAU=1 HALO_UJI_IRAMA=1 HALO_UJI_API=http://127.0.0.1:8990 HALO_UJI_SOLOIST=8991
# Seluruh layar dipotret begitu foto terakhirnya jadi.
tunggu() { for _ in $(seq 400); do [ -f "$AKHIR" ] && return; sleep 0.5; done; }
jalan() { # langkah, folder rumah
  if [ "$(uname)" = Darwin ]; then
    # Mac uji di GitHub tidak punya kartu grafis, satu gambar bisa makan sedetik lebih. Semua jedanya dilipatempatkan.
    awk '$1=="tunggu"{$2*=4}1' "$HALO_UJI_LANGKAH" > "$2/langkah.txt"
    (tunggu; screencapture -x "$akar/foto/layar-$1.png") &
    HALO_UJI_LANGKAH=$2/langkah.txt HOME=$2 perl -e 'alarm 240; exec @ARGV' "$akar/target/coba/halofy"
  else
    HOME=$2 XDG_DATA_HOME=$2/data HALO_LAYAR="$akar/foto/layar-$1.png" timeout 90 xvfb-run -a -s "-screen 0 1600x1000x24" dbus-run-session -- bash -c 'openbox & sleep 1; (for i in $(seq 80); do [ -f "$AKHIR" ] && break; sleep 0.5; done; import -window root "$HALO_LAYAR") & "$0"' "$akar/target/coba/halofy"
  fi
  echo "keluar: $?"
}
cd foto
r=$(mktemp -d /tmp/hf.XXXX)
AKHIR=$PWD/pertama.png HALO_UJI_LANGKAH=$akar/uji/pertama.txt jalan pertama "$r"
r=$(mktemp -d /tmp/hf.XXXX)
if [ "$(uname)" = Darwin ]; then d="$r/Library/Application Support/Halofy/sistem"; else d=$r/data/halofy/sistem; fi
mkdir -p "$d"
echo '{"klien":"0123456789abcdef0123456789abcdef","segar":"tiruan"}' > "$d/akun.dat"
AKHIR=$PWD/pulau2.png HALO_UJI_LANGKAH=$akar/uji/langkah.txt jalan utama "$r"
cat "$d/error.log" 2>/dev/null
kill $server
ls -la
for f in pertama beranda playlist menu main cari pulau1 pulau2; do
  [ -f $f.png ] || { echo "tidak ada: $f.png"; gagal=1; }
done
# Foto layar penuh dalam ukuran kecil ikut dicetak, supaya bisa dilihat dari log tanpa mengunduh apa pun.
for f in layar-utama main; do
  if [ "$(uname)" = Darwin ]; then sips -Z 900 -s format jpeg -s formatOptions 50 $f.png --out $f.jpg > /dev/null; else convert $f.png -resize 900x -quality 50 $f.jpg; fi
  echo "GAMBAR $f $(base64 < $f.jpg | tr -d '\n')"; rm -f $f.jpg
done
exit ${gagal:-0}
