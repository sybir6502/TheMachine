// Maszyna 6809 na płytce FabGL / TTGO VGA32 (ESP32, najlepiej WROVER z PSRAM).
//
// * VGA 640x240, 16 kolorów: terminal 80x25 albo grafika Maszyny 320x200;
// * klawiatura PS/2 (gniazdo KBD), kopia wejścia i wyjścia na USB (115200 b/s);
// * dźwięk generatora AY Maszyny przez DAC (GPIO 25, gniazdo audio);
// * RAM Maszyny w PSRAM (512 KB), bez PSRAM 64 KB;
// * dyski (BASIC, PS/M, BAZA) w partycji flasha "maszyna" (partitions.csv).
//
// Klawisze: F12 – terminal/grafika, Ctrl+B lub Pause – przerwanie (NMI),
// strzałki – ESC [A-D dla programów i bity $FF50 dla gier.
//
// Rdzeń Maszyny to biblioteka Rust (esp32/rust) – patrz esp32/README.md.

#include "fabgl.h"
#include "esp_partition.h"
#include <maszyna.h>

static const uint32_t CLOCK_HZ = 2000000;  // zegar 6809
static const uint32_t SAMPLE_RATE = 16000;
static const uint32_t SLICE = 2000;        // cykli na porcję (1 ms)

fabgl::VGA16Controller DisplayController;
fabgl::PS2Controller PS2Controller;

static const esp_partition_t *diskPart;

// ---------------------------------------------------------------------------
// Funkcje wymagane przez bibliotekę

extern "C" uint32_t mz_host_flash_size(void) {
  return diskPart ? diskPart->size : 0;
}

extern "C" void mz_host_flash_read(uint32_t off, uint8_t *buf, uint32_t len) {
  if (!diskPart || esp_partition_read(diskPart, off, buf, len) != ESP_OK)
    memset(buf, 0xFF, len);
}

extern "C" bool mz_host_flash_write(uint32_t off, const uint8_t *data) {
  if (!diskPart)
    return false;
  return esp_partition_erase_range(diskPart, off, 4096) == ESP_OK &&
         esp_partition_write(diskPart, off, data, 4096) == ESP_OK;
}

extern "C" void mz_host_serial_put(uint8_t b) {
  // bez blokowania, gdy nikt nie czyta portu
  if (Serial.availableForWrite() > 0)
    Serial.write(b);
}

extern "C" void mz_host_panic(const uint8_t *msg, size_t len) {
  Serial.write(msg, len);
  Serial.println();
  delay(2000);
  esp_restart();
  for (;;) {}
}

// ---------------------------------------------------------------------------
// Dźwięk: próbki z Maszyny (pętla główna) -> kolejka -> generator FabGL (zadanie dźwięku)

class MachineWave : public fabgl::WaveformGenerator {
public:
  static const int N = 2048;  // potęga 2
  int16_t buf[N];
  volatile uint32_t head = 0, tail = 0;  // head – zapis (pętla), tail – odczyt
  int16_t last = 0;

  void setFrequency(int) override {}

  int getSample() override {
    if (tail != head) {
      last = buf[tail & (N - 1)];
      tail = tail + 1;
    }
    return last >> 8;  // -128..127
  }

  void pump() {
    static int16_t tmp[256];
    uint32_t space = N - (head - tail);
    while (space > 0) {
      size_t n = mz_sound(tmp, space < 256 ? space : 256);
      if (n == 0)
        break;
      for (size_t i = 0; i < n; i++)
        buf[(head + i) & (N - 1)] = tmp[i];
      head = head + n;
      space -= n;
    }
    // nadmiar (np. gdy DAC nie nadąża) – odrzucić, żeby generator Maszyny nie czekał
    if (space == 0) {
      int16_t drop[64];
      while (mz_sound(drop, 64) > 0) {}
    }
  }
};

static SoundGenerator *soundGen;
static MachineWave wave;

// ---------------------------------------------------------------------------
// Klawiatura

static void keyboardPoll() {
  auto kb = PS2Controller.keyboard();
  if (!kb || !kb->isKeyboardAvailable())
    return;
  uint8_t bits = 0;
  if (kb->isVKDown(fabgl::VK_LEFT) || kb->isVKDown(fabgl::VK_KP_LEFT)) bits |= 1;
  if (kb->isVKDown(fabgl::VK_RIGHT) || kb->isVKDown(fabgl::VK_KP_RIGHT)) bits |= 2;
  if (kb->isVKDown(fabgl::VK_UP) || kb->isVKDown(fabgl::VK_KP_UP)) bits |= 4;
  if (kb->isVKDown(fabgl::VK_DOWN) || kb->isVKDown(fabgl::VK_KP_DOWN)) bits |= 8;
  if (kb->isVKDown(fabgl::VK_SPACE)) bits |= 16;
  mz_set_keys(bits);

  fabgl::VirtualKeyItem item;
  while (kb->virtualKeyAvailable() && kb->getNextVirtualKey(&item, 0)) {
    if (!item.down)
      continue;
    const char *seq = nullptr;
    switch (item.vk) {
      case fabgl::VK_F12: mz_toggle_view(); continue;
      case fabgl::VK_PAUSE: mz_break(); continue;
      case fabgl::VK_UP: case fabgl::VK_KP_UP: seq = "\x1b[A"; break;
      case fabgl::VK_DOWN: case fabgl::VK_KP_DOWN: seq = "\x1b[B"; break;
      case fabgl::VK_RIGHT: case fabgl::VK_KP_RIGHT: seq = "\x1b[C"; break;
      case fabgl::VK_LEFT: case fabgl::VK_KP_LEFT: seq = "\x1b[D"; break;
      case fabgl::VK_BACKSPACE: seq = "\x08"; break;
      default: break;
    }
    if (seq) {
      while (*seq) mz_key(*seq++);
    } else if (item.ASCII == 0x02) {
      mz_break();  // Ctrl+B
    } else if (item.ASCII) {
      mz_key(item.ASCII);
    }
  }
}

static void serialPoll() {
  while (Serial.available() > 0) {
    int b = Serial.read();
    if (b == 0x02)
      mz_break();
    else if (b >= 0)
      mz_key((uint8_t)b);
  }
}

// ---------------------------------------------------------------------------
// Obraz

static void redraw() {
  for (int y = 0; y < MZ_FRAME_H; y++)
    mz_render_row(y, DisplayController.sgetScanline(y));
}

// ---------------------------------------------------------------------------

void setup() {
  Serial.begin(115200);
  delay(100);

  PS2Controller.begin(PS2Preset::KeyboardPort0, KbdMode::GenerateVirtualKeys);

  DisplayController.begin();
  DisplayController.setResolution(VGA_640x240_60Hz);
  uint32_t pal[16];
  mz_palette(pal);
  for (int i = 0; i < 16; i++)
    DisplayController.setPaletteItem(i, RGB888(pal[i] >> 16, (pal[i] >> 8) & 0xFF, pal[i] & 0xFF));

  diskPart = esp_partition_find_first(ESP_PARTITION_TYPE_DATA, (esp_partition_subtype_t)0x40, "maszyna");
  if (!diskPart)
    Serial.println("maszyna: brak partycji \"maszyna\" (partitions.csv) - dyski tylko do odczytu");

  // RAM: 512 KB w PSRAM, inaczej 64 KB w pamięci wewnętrznej
  size_t ramLen = 512 * 1024;
  uint8_t *ram = psramFound() ? (uint8_t *)ps_malloc(ramLen) : nullptr;
  if (!ram) {
    ramLen = 64 * 1024;
    ram = (uint8_t *)malloc(ramLen);
  }
  if (!ram) {
    Serial.println("maszyna: za mało pamięci");
    for (;;) delay(1000);
  }
  uint32_t pages = mz_init(ram, ramLen, CLOCK_HZ, SAMPLE_RATE);
  char msg[64];
  int n = snprintf(msg, sizeof msg, "ESP32 VGA32: RAM %u KB%s\r\n", (unsigned)(pages * 16),
                   psramFound() ? " (PSRAM)" : "");
  mz_print((const uint8_t *)msg, n);
  Serial.print(msg);

  soundGen = new SoundGenerator(SAMPLE_RATE, GPIO_NUM_25, SoundGenMethod::DAC);
  soundGen->attach(&wave);
  wave.enable(true);
  soundGen->play(true);
}

void loop() {
  static uint32_t lastUs = micros();
  static uint64_t owed = 0;      // cykle do wykonania (dogonienie czasu rzeczywistego)
  static uint32_t lastFrameMs = 0, lastVersion = ~0u;

  uint32_t now = micros();
  owed += (uint64_t)(now - lastUs) * (CLOCK_HZ / 1000000);
  lastUs = now;
  // nie więcej niż 20 ms zaległości (Maszyna wolniejsza niż 2 MHz – zwalnia)
  if (owed > CLOCK_HZ / 50)
    owed = CLOCK_HZ / 50;
  while (owed >= SLICE) {
    uint32_t done = mz_run(SLICE);
    owed = owed > done ? owed - done : 0;
    wave.pump();
    if (micros() - now > 5000)
      break;
  }

  keyboardPoll();
  serialPoll();
  wave.pump();

  uint32_t ms = millis();
  mz_idle(ms);
  if (ms - lastFrameMs >= 33) {  // obraz 30 razy na sekundę
    lastFrameMs = ms;
    uint32_t v = mz_frame();
    if (v != lastVersion) {
      lastVersion = v;
      redraw();
    }
  }
}
