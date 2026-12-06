//! Generator interpretera 6502 w asemblerze 6809 (tryb dokładny i kod, którego
//! nie udało się przetłumaczyć statycznie). Stan 6502 trzymany jest w pamięci:
//! R_A, R_X, R_Y, R_CC (znaczniki w układzie CC 6809), R_PC; stos przez U.

use crate::opcodes::{table, Mnem, Mode, Op};
use std::collections::HashMap;
use std::fmt::Write;

/// Prolog trybu adresowania: dla odczytu kończy się X = wskaźnik operandu,
/// dla zapisu/RMW zostawia adres NES w R_EA.
fn prologue(op: &Op, s: &mut String) {
    let pen = |s: &mut String| {
        if op.page {
            s.push_str("        INC R_CYC\n");
        }
    };
    match op.mode {
        Mode::Imp | Mode::Acc | Mode::Rel | Mode::Ind => {}
        Mode::Imm => s.push_str("        LDX R_FP\n        LEAX 1,X\n"),
        Mode::Zp => s.push_str("        LDX R_FP\n        LDB 1,X\n        CLRA\n        STD R_EA\n"),
        Mode::Zpx | Mode::Zpy => {
            let r = if op.mode == Mode::Zpx { "R_X" } else { "R_Y" };
            let _ = write!(s, "        LDX R_FP\n        LDB 1,X\n        ADDB {r}\n        CLRA\n        STD R_EA\n");
        }
        Mode::Abs => s.push_str("        LDX R_FP\n        LDD 1,X\n        EXG A,B\n        STD R_EA\n"),
        Mode::Abx | Mode::Aby => {
            let r = if op.mode == Mode::Abx { "R_X" } else { "R_Y" };
            let _ = write!(s, "        LDX R_FP\n        LDD 1,X\n        EXG A,B\n        ADDB {r}\n        BCC @A\n        INCA\n");
            pen(s);
            s.push_str("@A      STD R_EA\n");
        }
        Mode::Izx => s.push_str("        LDX R_FP\n        LDB 1,X\n        JSR IZX_EA\n        LDD R_T0\n        STD R_EA\n"),
        Mode::Izy => {
            s.push_str("        LDX R_FP\n        LDB 1,X\n        JSR IZY_EA\n        BCC @A\n");
            pen(s);
            s.push_str("@A      LDD R_T0\n        STD R_EA\n");
        }
    }
}

/// Odczyt operandu: X = wskaźnik (dla trybu natychmiastowego już ustawiony).
fn read(op: &Op, s: &mut String) {
    if op.mode != Mode::Imm {
        s.push_str("        LDX R_EA\n        JSR MAPRD\n");
    }
}

/// RMW: wartość do R_OP.
fn rmw_load(op: &Op, s: &mut String) {
    read(op, s);
    s.push_str("        LDB ,X\n        STB R_OP\n");
}

/// RMW: zapis R_OP pod R_EA (zachowuje B).
const RMW_STORE: &str = "        PSHS B\n        LDB R_OP\n        LDX R_EA\n        JSR MAPWR\n        PULS B\n";

fn body(op: &Op, decimal: bool) -> Option<String> {
    use Mnem::*;
    let mut s = String::new();
    prologue(op, &mut s);
    let acc = op.mode == Mode::Acc;
    match op.mnem {
        Lda | Ldx | Ldy | Lax => {
            read(op, &mut s);
            s.push_str("        LDA ,X\n        TFR CC,B\n");
            match op.mnem {
                Lda => s.push_str("        STA R_A\n"),
                Ldx => s.push_str("        STA R_X\n"),
                Ldy => s.push_str("        STA R_Y\n"),
                _ => s.push_str("        STA R_A\n        STA R_X\n"),
            }
            s.push_str("        JMP I_MNZ\n");
        }
        Sta | Stx | Sty | Sax => {
            match op.mnem {
                Sta => s.push_str("        LDB R_A\n"),
                Stx => s.push_str("        LDB R_X\n"),
                Sty => s.push_str("        LDB R_Y\n"),
                _ => s.push_str("        LDB R_A\n        ANDB R_X\n"),
            }
            s.push_str("        LDX R_EA\n        JSR MAPWR\n        JMP I_DONE\n");
        }
        Adc => {
            read(op, &mut s);
            if decimal {
                s.push_str("        TST R_D\n        BNE @D\n");
            }
            s.push_str("        LDB R_CC\n        TFR B,CC\n        LDA R_A\n        ADCA ,X\n        TFR CC,B\n        STA R_A\n        JMP I_MALL\n");
            if decimal {
                s.push_str("@D      LDB R_CC\n        TFR B,CC\n        LDA R_A\n        LDB ,X\n        JSR RT_ADCD\n        TFR CC,B\n        STA R_A\n        JMP I_MALL\n");
            }
        }
        Sbc => {
            read(op, &mut s);
            if decimal {
                s.push_str("        TST R_D\n        BNE @D\n");
            }
            s.push_str("        LDB R_CC\n        EORB #1\n        TFR B,CC\n        LDA R_A\n        SBCA ,X\n        TFR CC,B\n        EORB #1\n        STA R_A\n        JMP I_MALL\n");
            if decimal {
                s.push_str("@D      LDB R_CC\n        EORB #1\n        TFR B,CC\n        LDA R_A\n        LDB ,X\n        JSR RT_SBCD\n        TFR CC,B\n        EORB #1\n        STA R_A\n        JMP I_MALL\n");
            }
        }
        And | Ora | Eor => {
            read(op, &mut s);
            let m = match op.mnem {
                And => "ANDA",
                Ora => "ORA",
                _ => "EORA",
            };
            let _ = write!(s, "        LDA R_A\n        {m} ,X\n        TFR CC,B\n        STA R_A\n        JMP I_MNZ\n");
        }
        Cmp | Cpx | Cpy => {
            read(op, &mut s);
            let r = match op.mnem {
                Cmp => "R_A",
                Cpx => "R_X",
                _ => "R_Y",
            };
            let _ = write!(s, "        LDA {r}\n        CMPA ,X\n        TFR CC,B\n        EORB #1\n        JMP I_MNZC\n");
        }
        Bit => {
            read(op, &mut s);
            s.push_str(
                "        LDB ,X\n        STB R_BM\n        LDB R_CC\n        ANDB #$F1\n        TST R_BM\n        BPL @B\n        ORB #8\n\
                 @B      LDA R_BM\n        BITA #$40\n        BEQ @C\n        ORB #2\n\
                 @C      ANDA R_A\n        BNE @D\n        ORB #4\n\
                 @D      STB R_CC\n        JMP I_DONE\n",
            );
        }
        Asl | Lsr | Rol | Ror => {
            let m = match op.mnem {
                Asl => "ASL",
                Lsr => "LSR",
                Rol => "ROL",
                _ => "ROR",
            };
            if acc {
                let _ = write!(s, "        LDB R_CC\n        TFR B,CC\n        LDA R_A\n        {m}A\n        TFR CC,B\n        STA R_A\n        JMP I_MNZC\n");
            } else {
                rmw_load(op, &mut s);
                let _ = write!(s, "        LDB R_CC\n        TFR B,CC\n        {m} R_OP\n        TFR CC,B\n");
                s.push_str(RMW_STORE);
                s.push_str("        JMP I_MNZC\n");
            }
        }
        Inc | Dec => {
            rmw_load(op, &mut s);
            let m = if op.mnem == Inc { "INC" } else { "DEC" };
            let _ = write!(s, "        {m} R_OP\n        TFR CC,B\n");
            s.push_str(RMW_STORE);
            s.push_str("        JMP I_MNZ\n");
        }
        Inx | Iny | Dex | Dey => {
            let (m, r) = match op.mnem {
                Inx => ("INC", "R_X"),
                Iny => ("INC", "R_Y"),
                Dex => ("DEC", "R_X"),
                _ => ("DEC", "R_Y"),
            };
            let _ = write!(s, "        {m} {r}\n        TFR CC,B\n        JMP I_MNZ\n");
        }
        Tax | Tay | Txa | Tya => {
            let (f, t) = match op.mnem {
                Tax => ("R_A", "R_X"),
                Tay => ("R_A", "R_Y"),
                Txa => ("R_X", "R_A"),
                _ => ("R_Y", "R_A"),
            };
            let _ = write!(s, "        LDA {f}\n        STA {t}\n        TFR CC,B\n        JMP I_MNZ\n");
        }
        Tsx => s.push_str("        TFR U,D\n        DECB\n        STB R_X\n        TFR CC,B\n        JMP I_MNZ\n"),
        Txs => s.push_str("        LDB R_X\n        LDX #$0101\n        ABX\n        TFR X,U\n        JMP I_DONE\n"),
        Pha => s.push_str("        LDA R_A\n        STA ,-U\n        JMP I_DONE\n"),
        Php => s.push_str("        LDB R_CC\n        JSR CC2P\n        ORB #$30\n        STB ,-U\n        JMP I_DONE\n"),
        Pla => s.push_str("        LDA ,U+\n        TFR CC,B\n        STA R_A\n        JMP I_MNZ\n"),
        Plp => s.push_str("        LDB ,U+\n        JSR P2CC\n        STB R_CC\n        JMP I_DONE\n"),
        Clc | Sec | Clv => {
            let i = match op.mnem {
                Clc => "ANDB #$FE",
                Sec => "ORB #$01",
                _ => "ANDB #$FD",
            };
            let _ = write!(s, "        LDB R_CC\n        {i}\n        STB R_CC\n        JMP I_DONE\n");
        }
        Cli => s.push_str("        CLR R_I\n        CLR NIFL\n        JMP I_DONE\n"),
        Sei => s.push_str("        LDB #4\n        STB R_I\n        LDB #1\n        STB NIFL\n        JMP I_DONE\n"),
        Cld => s.push_str("        CLR R_D\n        JMP I_DONE\n"),
        Sed => s.push_str("        LDB #8\n        STB R_D\n        JMP I_DONE\n"),
        Nop => {
            if !matches!(op.mode, Mode::Imp | Mode::Imm) {
                read(op, &mut s);
            }
            s.push_str("        JMP I_DONE\n");
        }
        Bpl | Bmi | Bvc | Bvs | Bcc | Bcs | Bne | Beq => {
            let (mask, taken_if_set) = match op.mnem {
                Bpl => (8, false),
                Bmi => (8, true),
                Bvc => (2, false),
                Bvs => (2, true),
                Bcc => (1, false),
                Bcs => (1, true),
                Bne => (4, false),
                _ => (4, true),
            };
            let br = if taken_if_set { "LBNE" } else { "LBEQ" };
            let _ = write!(s, "        LDB R_CC\n        BITB #{mask}\n        {br} I_TAKE\n        JMP I_DONE\n");
        }
        Jmp => {
            if op.mode == Mode::Abs {
                s.push_str("        LDX R_FP\n        LDD 1,X\n        EXG A,B\n        STD R_PC\n        JMP I_DONE\n");
            } else {
                s.push_str(
                    "        LDX R_FP\n        LDD 1,X\n        EXG A,B\n        STD R_T1\n\
                     \x20       LDA R_T1\n        LDB R_T1+1\n        INCB\n        TFR D,X\n        JSR MAPRD\n        LDA ,X\n        STA R_PC\n\
                     \x20       LDX R_T1\n        JSR MAPRD\n        LDA ,X\n        STA R_PC+1\n        JMP I_DONE\n",
                );
            }
        }
        // cel czytany przed odłożeniem adresu powrotu (jak 6502)
        Jsr => s.push_str(
            "        LDX R_FP\n        LDD 1,X\n        EXG A,B\n        STD R_T1\n        LDD R_PC\n        SUBD #1\n        STA ,-U\n        STB ,-U\n        LDD R_T1\n        STD R_PC\n        JMP I_DONE\n",
        ),
        Rts => s.push_str("        PULU D\n        EXG A,B\n        ADDD #1\n        STD R_PC\n        JMP I_DONE\n"),
        Rti => s.push_str("        PULU B\n        JSR P2CC\n        STB R_CC\n        PULU D\n        EXG A,B\n        STD R_PC\n        JMP I_DONE\n"),
        Brk => s.push_str(
            "        LDD R_PC\n        ADDD #1\n        STA ,-U\n        STB ,-U\n        LDB R_CC\n        JSR CC2P\n        ORB #$30\n        STB ,-U\n\
             \x20       LDB #4\n        STB R_I\n        LDB #1\n        STB NIFL\n\
             \x20       LDX #$FFFE\n        JSR MAPRD\n        LDB ,X\n        STB R_PC+1\n        LDX #$FFFF\n        JSR MAPRD\n        LDA ,X\n        STA R_PC\n        JMP I_DONE\n",
        ),
        Dcp | Isc => {
            rmw_load(op, &mut s);
            let m = if op.mnem == Dcp { "DEC" } else { "INC" };
            let _ = write!(s, "        {m} R_OP\n");
            s.push_str(RMW_STORE);
            if op.mnem == Dcp {
                s.push_str("        LDA R_A\n        CMPA R_OP\n        TFR CC,B\n        EORB #1\n        JMP I_MNZC\n");
            } else {
                s.push_str("        LDB R_CC\n        EORB #1\n        TFR B,CC\n        LDA R_A\n        SBCA R_OP\n        TFR CC,B\n        EORB #1\n        STA R_A\n        JMP I_MALL\n");
            }
        }
        Slo | Rla | Sre | Rra => {
            rmw_load(op, &mut s);
            let (sh, alu) = match op.mnem {
                Slo => ("ASL", "ORA"),
                Rla => ("ROL", "ANDA"),
                Sre => ("LSR", "EORA"),
                _ => ("ROR", "ADCA"),
            };
            let _ = write!(s, "        LDB R_CC\n        TFR B,CC\n        {sh} R_OP\n        TFR CC,B\n        STB R_TMP\n");
            s.push_str(RMW_STORE);
            if op.mnem == Rra {
                s.push_str("        LDB R_TMP\n        TFR B,CC\n        LDA R_A\n        ADCA R_OP\n        TFR CC,B\n        STA R_A\n        JMP I_MALL\n");
            } else {
                // N, Z z wyniku operacji, C z przesunięcia
                let _ = write!(
                    s,
                    "        LDA R_A\n        {alu} R_OP\n        STA R_A\n        TFR CC,B\n        ANDB #$0C\n        STB R_BM\n        LDB R_TMP\n        ANDB #$F3\n        ORB R_BM\n        JMP I_MNZC\n"
                );
            }
        }
        Anc => {
            read(op, &mut s);
            s.push_str("        LDA R_A\n        ANDA ,X\n        TFR CC,B\n        STA R_A\n        ANDB #$FE\n        TSTA\n        BPL @E\n        ORB #1\n@E      JMP I_MNZC\n");
        }
        Alr => {
            read(op, &mut s);
            s.push_str("        LDA R_A\n        ANDA ,X\n        LSRA\n        TFR CC,B\n        STA R_A\n        JMP I_MNZC\n");
        }
        Arr => {
            read(op, &mut s);
            s.push_str(
                "        LDB R_CC\n        TFR B,CC\n        LDA R_A\n        ANDA ,X\n        RORA\n        STA R_A\n\
                 \x20       LDB R_CC\n        ANDB #$F0\n        TSTA\n        BPL @F\n        ORB #8\n@F      TSTA\n        BNE @G\n        ORB #4\n\
                 @G      BITA #$40\n        BEQ @H\n        ORB #1\n@H      ANDA #$60\n        BEQ @I\n        CMPA #$60\n        BEQ @I\n        ORB #2\n\
                 @I      STB R_CC\n        JMP I_DONE\n",
            );
        }
        Axs => {
            read(op, &mut s);
            s.push_str("        LDA R_A\n        ANDA R_X\n        SUBA ,X\n        TFR CC,B\n        EORB #1\n        STA R_X\n        JMP I_MNZC\n");
        }
        Kil | Xaa | Ahx | Shy | Shx | Tas | Las => return None,
    }
    Some(s)
}

/// Kod interpretera: procedury rozkazów i tablice długości, cykli i adresów.
/// `decimal`: ADC/SBC sprawdzają znacznik D (tryb dziesiętny, Atari).
pub fn generate(decimal: bool) -> String {
    let mut out = String::new();
    let mut names: Vec<String> = Vec::with_capacity(256);
    let mut seen: HashMap<String, String> = HashMap::new();
    for (code, op) in table().iter().enumerate() {
        match body(op, decimal) {
            None => names.push("I_KIL".into()),
            Some(b) => {
                if let Some(n) = seen.get(&b) {
                    names.push(n.clone());
                    continue;
                }
                let name = format!("H{code:02X}");
                // etykiety lokalne @X -> unikalne
                let text = b.replace('@', &format!("{name}_"));
                let _ = writeln!(out, "{name}");
                out.push_str(&text);
                seen.insert(b, name.clone());
                names.push(name);
            }
        }
    }
    out.push_str("ILEN\n");
    for row in table().chunks(16) {
        let v: Vec<String> = row.iter().map(|o| o.mode.len().to_string()).collect();
        let _ = writeln!(out, "        FCB {}", v.join(","));
    }
    out.push_str("ICYC\n");
    for row in table().chunks(16) {
        let v: Vec<String> = row.iter().map(|o| o.cycles.to_string()).collect();
        let _ = writeln!(out, "        FCB {}", v.join(","));
    }
    out.push_str("IHND\n");
    for row in names.chunks(8) {
        let _ = writeln!(out, "        FDB {}", row.join(","));
    }
    out
}
