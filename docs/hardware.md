# Hardware

## Bill of materials

| Item | Notes |
|---|---|
| Waveshare **ESP32-P4-WIFI6-DEV-KIT** | ESP32-P4NRW32X: 2× RISC-V HP cores @ 400 MHz, **32 MB PSRAM** (in package), **16 MB flash**, 100 Mbit Ethernet (RJ45), ESP32-C6 co-processor for Wi-Fi 6 / BT 5 over SDIO, onboard mic + codec, speaker header, 3.5 mm jack, TF slot, 40-pin header (28 free GPIO), USB-C (native USB + UART via CH343P). Waveshare recommends **ESP-IDF v5.5.x**. |
| Waveshare **2inch Capacitive Touch LCD** | 240×320 IPS, 262K colours, **ST7789** (SPI), **CST816D** touch (I2C), onboard level shifter and TF slot, 3.3 V/5 V. [Product page](https://www.waveshare.com/product/2inch-capacitive-touch-lcd.htm) |
| 1+ **Ether Dream** (1/2/4) | Ethernet ILDA DAC, up to 100 kpps |
| Unmanaged Ethernet switch | Only needed for more than one DAC |
| ILDA projector(s) | Must have a working hardware interlock / e-stop |

Specs above are from Waveshare's docs site (docs.waveshare.com). The PHY chip
and the codec part number aren't stated in text; confirm both from the
schematic during phase 0.

## Display wiring (15-pin header -> 40-pin header)

The module exposes `VCC, 3V3, GND, MISO, MOSI, SCLK, SD_CS, LCD_CS, LCD_DC,
LCD_RST, LCD_BL, TP_SDA, TP_SCL, TP_INT, TP_RST`. P4 GPIO choices are **TBD**
until checked against the board pinout image (some header pins are shared with
on-board functions).

| Display | P4 GPIO | Peripheral |
|---|---|---|
| SCLK | TBD | SPI2 CLK |
| MOSI | TBD | SPI2 MOSI |
| MISO | TBD (only for the SD card) | SPI2 MISO |
| LCD_CS | TBD | SPI2 CS0 |
| LCD_DC | TBD | GPIO |
| LCD_RST | TBD | GPIO |
| LCD_BL | TBD | LEDC PWM |
| TP_SDA / TP_SCL | TBD | I2C (can share the codec's bus if addresses don't clash) |
| TP_INT | TBD | GPIO interrupt |
| TP_RST | TBD | GPIO |
| SD_CS | TBD | SPI2 CS1 (optional) |

At 80 MHz SPI a full 240×320×16-bit frame takes ~15 ms. The UI only repaints
dirty regions, so typical updates take well under that.

## Laser network topologies

```text
Direct:   [P4 RJ45] ──────────────── [Ether Dream]

Switched: [P4 RJ45] ── [switch] ──┬── [Ether Dream #1]
                                  ├── [Ether Dream #2]
                                  └── [Ether Dream #3]
```

The P4 serves DHCP on this segment (default `192.168.77.1/24`). Don't plug this
switch into your home router. If you have to, turn off the P4's DHCP server in
settings and let the router assign addresses (discovery still works).

## Wi-Fi via the ESP32-C6

The P4 has no radio. The C6 runs Espressif's **esp_hosted** slave firmware, and
the P4 uses `esp_wifi_remote` + `esp_hosted`, which `esp-idf-svc` 0.54
supports (`EspWifi` works unchanged). Waveshare ships the C6 with compatible
firmware. If the host and slave versions drift, reflash the C6 from the
esp_hosted repo (procedure goes here in phase 0).

## Audio input

| Option | Use when |
|---|---|
| Onboard MEMS mic (default) | Reacting to the room; zero wiring |
| External I2S ADC (e.g. PCM1808) on the 40-pin header | Clean line-in from a DJ mixer: far better beat tracking, no feedback from bass |
| Network audio (future) | Audio analysis on another machine, controls sent over the API |
