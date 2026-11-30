//! Wczytywanie plików iNES (`.nes`).

#[derive(Clone, Debug)]
pub struct Rom {
    /// PRG-ROM: 16 lub 32 KB.
    pub prg: Vec<u8>,
    /// CHR-ROM (8 KB) albo pusty, gdy kartridż ma CHR-RAM.
    pub chr: Vec<u8>,
    pub mapper: u8,
    /// 0 poziome, 1 pionowe, 4 cztery ekrany.
    pub mirroring: u8,
    pub battery: bool,
}

impl Rom {
    pub fn parse(data: &[u8]) -> Result<Rom, String> {
        if data.len() < 16 || &data[0..4] != b"NES\x1A" {
            return Err("to nie jest plik iNES (brak nagłówka NES\\x1A)".into());
        }
        let prg_banks = data[4] as usize;
        let chr_banks = data[5] as usize;
        let f6 = data[6];
        let f7 = data[7];
        let mut mapper = (f6 >> 4) | (f7 & 0xF0);
        // stare narzędzia wpisywały śmieci w bajty 7-15
        if data[12..16].iter().any(|&b| b != 0) {
            mapper &= 0x0F;
        }
        let trainer = f6 & 4 != 0;
        let mut off = 16 + if trainer { 512 } else { 0 };
        let prg_len = prg_banks * 0x4000;
        let chr_len = chr_banks * 0x2000;
        if data.len() < off + prg_len + chr_len {
            return Err(format!("plik za krótki: PRG {prg_len} B, CHR {chr_len} B"));
        }
        let prg = data[off..off + prg_len].to_vec();
        off += prg_len;
        let chr = data[off..off + chr_len].to_vec();
        let mirroring = if f6 & 8 != 0 { 4 } else { f6 & 1 };
        Ok(Rom { prg, chr, mapper, mirroring, battery: f6 & 2 != 0 })
    }

    /// Obsługiwane: mapper 0 (NROM-128/256) z CHR-ROM 8 KB lub CHR-RAM.
    pub fn check_supported(&self) -> Result<(), String> {
        if self.mapper != 0 {
            return Err(format!("mapper {} nie jest obsługiwany (tylko 0 = NROM)", self.mapper));
        }
        if self.prg.len() != 0x4000 && self.prg.len() != 0x8000 {
            return Err(format!("PRG-ROM {} B: NROM ma 16 albo 32 KB", self.prg.len()));
        }
        if !self.chr.is_empty() && self.chr.len() != 0x2000 {
            return Err(format!("CHR-ROM {} B: NROM ma 8 KB", self.chr.len()));
        }
        Ok(())
    }

    /// Obraz $8000-$FFFF (NROM-128 powtórzony dwa razy).
    pub fn prg_image(&self) -> Vec<u8> {
        if self.prg.len() == 0x4000 {
            let mut v = self.prg.clone();
            v.extend_from_slice(&self.prg);
            v
        } else {
            self.prg.clone()
        }
    }

    pub fn chr_ram(&self) -> bool {
        self.chr.is_empty()
    }
}
