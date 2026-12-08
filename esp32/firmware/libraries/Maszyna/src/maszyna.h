// Maszyna 6809 – interfejs C biblioteki maszyna-esp32 (Rust, esp32/rust/src/lib.rs).
// Biblioteka jest prekompilowana: src/esp32/libmaszyna_esp32.a (esp32/build.sh).
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Obraz: 640x240, 16 kolorów; wiersz w formacie VGA16 FabGL (2 punkty na bajt,
// lewy w bitach 7-4).
#define MZ_FRAME_W   640
#define MZ_FRAME_H   240
#define MZ_ROW_BYTES 320

// ---- funkcje biblioteki ----

// RAM Maszyny (wielokrotność 16 KB, min. 64 KB), zegar 6809 w Hz, próbki dźwięku/s.
// Zwraca liczbę stron RAM po 16 KB.
uint32_t mz_init(uint8_t *ram, size_t ram_len, uint32_t clock_hz, uint32_t sample_rate);
// Wykonuje około `cycles` cykli; zwraca wykonane.
uint32_t mz_run(uint32_t cycles);
void mz_key(uint8_t ch);              // znak do terminala
void mz_break(void);                  // NMI (Ctrl+B)
void mz_set_keys(uint8_t bits);       // $FF50: b0 lewo, b1 prawo, b2 góra, b3 dół, b4 spacja
void mz_idle(uint32_t now_ms);        // zapis zmienionych bloków dysków do flasha
void mz_serial_echo(bool on);         // kopia wyjścia na port szeregowy
void mz_print(const uint8_t *text, size_t len);
void mz_toggle_view(void);            // terminal / grafika
void mz_palette(uint32_t *out16);     // 16 x 0xRRGGBB
uint32_t mz_frame(void);              // licznik zmian obrazu
void mz_render_row(uint32_t y, uint8_t *out);
size_t mz_sound(int16_t *buf, size_t n);

// ---- funkcje dostarczane przez firmware ----

uint32_t mz_host_flash_size(void);
void mz_host_flash_read(uint32_t off, uint8_t *buf, uint32_t len);
bool mz_host_flash_write(uint32_t off, const uint8_t *block4k);
void mz_host_serial_put(uint8_t b);
void mz_host_panic(const uint8_t *msg, size_t len) __attribute__((noreturn));

#ifdef __cplusplus
}
#endif
