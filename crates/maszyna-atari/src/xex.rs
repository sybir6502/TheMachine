//! Pliki wykonywalne Atari (`.xex`, format DOS): segmenty `start, koniec, dane`
//! (nagłówek `$FFFF` przed pierwszym, opcjonalnie przed kolejnymi), `INITAD`
//! (`$02E2`) wołany po segmencie, który go ustawił, `RUNAD` (`$02E0`) na końcu.
//!
//! Plik leży w porcie programu karty Atari (`$D100` dane, `$D101` = 1, dopóki
//! zostały bajty). Wczytuje go mała ładowarka 6502 w wolnym miejscu ROM AltirraOS
//! (`$F315`), wołana zamiast startu z dyskietki: ładuje segmenty, woła INITAD,
//! potem ustawia DOSVEC na RUNAD (domyślnie początek pierwszego segmentu), więc
//! system po starcie skacze do programu, tak jak po wczytaniu przez DOS.

use crate::asm6502::assemble;
use crate::os::{OS_BASE, OS_SIZE};

/// Wolne miejsce w AltirraOS 3.11 (217 bajtów `$FF`) i wywołanie startu z dyskietki.
const FREE: (u16, u16) = (0xF315, 0xF3EE);
const BOOT_CALL: u16 = 0xF1DF;
const DISK_BOOT: u16 = 0xF21D;

/// Segment pliku: adres początku i dane.
#[derive(Clone, Debug)]
pub struct Segment {
    pub start: u16,
    pub data: Vec<u8>,
}

/// Rozbiór pliku `.xex` (sprawdzenie poprawności).
pub fn parse(file: &[u8]) -> Result<Vec<Segment>, String> {
    if file.len() < 2 || file[0] != 0xFF || file[1] != 0xFF {
        return Err("plik .xex musi zaczynać się nagłówkiem $FF $FF".into());
    }
    let mut segs = Vec::new();
    let mut i = 2;
    let word = |i: usize| u16::from_le_bytes([file[i], file[i + 1]]);
    while i < file.len() {
        if i + 4 > file.len() {
            return Err(format!("plik .xex: niepełny nagłówek segmentu (bajt {i})"));
        }
        let mut start = word(i);
        if start == 0xFFFF {
            i += 2;
            if i + 4 > file.len() {
                return Err(format!("plik .xex: niepełny nagłówek segmentu (bajt {i})"));
            }
            start = word(i);
        }
        let end = word(i + 2);
        i += 4;
        if end < start {
            return Err(format!("plik .xex: segment ${start:04X}-${end:04X} ma koniec przed początkiem"));
        }
        let n = (end - start) as usize + 1;
        if i + n > file.len() {
            return Err(format!("plik .xex: segment ${start:04X}-${end:04X} urwany ({} z {n} B)", file.len() - i));
        }
        if end >= 0xC000 {
            return Err(format!("plik .xex: segment ${start:04X}-${end:04X} sięga poza RAM (do $BFFF)"));
        }
        segs.push(Segment { start, data: file[i..i + n].to_vec() });
        i += n;
    }
    if segs.is_empty() {
        return Err("plik .xex bez segmentów".into());
    }
    Ok(segs)
}

/// Adresy startowe: każdy INITAD (wołany po segmencie) i RUNAD (domyślnie
/// początek pierwszego segmentu) – wejścia kodu dla tłumacza.
pub fn entries(segs: &[Segment]) -> Vec<u16> {
    let mut ram = [0u8; 4];
    let mut out = Vec::new();
    let mut run_set = false;
    for s in segs {
        let mut init_set = false;
        for (k, &b) in s.data.iter().enumerate() {
            let a = s.start as usize + k;
            if (0x02E0..0x02E4).contains(&a) {
                ram[a - 0x02E0] = b;
                init_set |= a >= 0x02E2;
                run_set |= a < 0x02E2;
            }
        }
        if init_set {
            out.push(u16::from_le_bytes([ram[2], ram[3]]));
        }
    }
    out.push(if run_set { u16::from_le_bytes([ram[0], ram[1]]) } else { segs[0].start });
    out
}

const LOADER: &str = "
PORT    = $D100
PSTAT   = $D101
RUNAD   = $02E0
INITAD  = $02E2
BOOTQ   = $09
DOSVEC  = $0A
DOSINI  = $0C
PTR     = $43
PEND    = $45
DISKBT  = $F21D

        .org $F315
xhook:  lda PSTAT
        bne @go
        jmp DISKBT
@go:    lda #0
        sta RUNAD
        sta RUNAD+1
@seg:   lda PSTAT
        beq @done
        jsr rdb
        sta PTR
        jsr rdb
        sta PTR+1
        and PTR
        cmp #$FF
        beq @seg
        jsr rdb
        sta PEND
        jsr rdb
        sta PEND+1
        lda RUNAD
        ora RUNAD+1
        bne @ni
        lda PTR
        sta RUNAD
        lda PTR+1
        sta RUNAD+1
@ni:    lda #<xrts
        sta INITAD
        lda #>xrts
        sta INITAD+1
        ldy #0
@cp:    lda PORT
        sta (PTR),y
        lda PTR
        cmp PEND
        lda PTR+1
        sbc PEND+1
        bcs @end
        inc PTR
        bne @cp
        inc PTR+1
        jmp @cp
@end:   jsr @init
        jmp @seg
@init:  jmp (INITAD)
@done:  lda RUNAD
        sta DOSVEC
        lda RUNAD+1
        sta DOSVEC+1
        lda #<xrts
        sta DOSINI
        lda #>xrts
        sta DOSINI+1
        lda BOOTQ
        ora #1
        sta BOOTQ
xrts:   rts
rdb:    lda PORT
        rts
";

/// AltirraOS z ładowarką: `None`, gdy obraz systemu nie jest znanym AltirraOS 3.11
/// (inne miejsce wywołania startu z dyskietki).
pub fn patch_os(os: &[u8]) -> Result<&'static [u8], String> {
    if os.len() != OS_SIZE {
        return Err("system operacyjny musi mieć 10 KB".into());
    }
    let at = |a: u16| (a - OS_BASE) as usize;
    let call = &os[at(BOOT_CALL)..at(BOOT_CALL) + 3];
    let free = &os[at(FREE.0)..at(FREE.1)];
    if call != [0x20, DISK_BOOT as u8, (DISK_BOOT >> 8) as u8] || free.iter().any(|&b| b != 0xFF) {
        return Err("pliki .xex działają tylko z AltirraOS 3.11 (--os altirra)".into());
    }
    let img = assemble(LOADER)?;
    let code = img.range(FREE.0, FREE.1 as u32);
    let end = img.sym("rdb") as usize + 4;
    assert!(end <= FREE.1 as usize, "ładowarka .xex za duża");
    let mut out = os.to_vec();
    out[at(FREE.0)..at(FREE.1)].copy_from_slice(&code);
    for a in end..FREE.1 as usize {
        out[at(a as u16)] = 0xFF;
    }
    let hook = img.sym("xhook");
    out[at(BOOT_CALL) + 1..at(BOOT_CALL) + 3].copy_from_slice(&hook.to_le_bytes());
    Ok(Box::leak(out.into_boxed_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_segments() {
        let f = [0xFF, 0xFF, 0x00, 0x20, 0x01, 0x20, 1, 2, 0xFF, 0xFF, 0xE0, 0x02, 0xE1, 0x02, 0x00, 0x20];
        let s = parse(&f).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].start, s[0].data.len()), (0x2000, 2));
        assert_eq!((s[1].start, s[1].data.clone()), (0x02E0, vec![0x00, 0x20]));
        assert!(parse(&f[..7]).is_err());
        assert!(parse(&[0, 0]).is_err());
    }

    #[test]
    fn loader_fits() {
        patch_os(crate::os::altirra()).unwrap();
        assert!(patch_os(crate::os::rom()).is_err());
    }
}
