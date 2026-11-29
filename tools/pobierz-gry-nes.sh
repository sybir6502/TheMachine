#!/bin/sh
# Pobiera gry NES na wolnych licencjach, na których sprawdzany jest tłumacz
# (maszyna nes translate/compare). Pliki trafiają do katalogu gry-nes/.
#
#   Thwaite              – Damian Yerrick, GPL-3.0     https://github.com/pinobatch/thwaite-nes
#   Concentration Room   – Damian Yerrick, GPL-3.0     https://github.com/pinobatch/croom-nes
#   robotfindskitten     – Damian Yerrick, zlib        https://github.com/pinobatch/rfk-nes
#   openNES Snake        – Sebastian Dine, zlib        https://github.com/sebastiandine/openNES-Snake
#
# Licencje GPL i zlib pozwalają modyfikować i tłumaczyć program; obraz dysku
# z przetłumaczoną grą GPL jest utworem zależnym na tej samej licencji
# (źródła gry są w podanych repozytoriach).
set -e
cd "$(dirname "$0")/.."
mkdir -p gry-nes
get() {
    echo "$1"
    curl -fsSL -o "gry-nes/$1" "$2"
}
get thwaite.nes https://github.com/pinobatch/thwaite-nes/releases/download/v0.04/thwaite.nes
get croom.nes https://github.com/pinobatch/croom-nes/releases/download/v0.02a/croom.nes
get robotfindskitten.nes https://github.com/pinobatch/rfk-nes/releases/download/v0.10/robotfindskitten.nes
get snake.nes https://github.com/sebastiandine/openNES-Snake/releases/download/v1.0.9/openNES-Snake-1.0.9.nes
echo "gotowe: gry-nes/"
