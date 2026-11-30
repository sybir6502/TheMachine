//! Tablica rozkazów procesora 6502 (2A03): mnemonik, tryb adresowania, cykle.
//! Wspólna dla wzorcowego interpretera i tłumacza.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Imp,
    Acc,
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Abx,
    Aby,
    Ind,
    Izx,
    Izy,
    Rel,
}

impl Mode {
    /// Długość rozkazu w bajtach.
    pub fn len(self) -> u16 {
        match self {
            Mode::Imp | Mode::Acc => 1,
            Mode::Imm | Mode::Zp | Mode::Zpx | Mode::Zpy | Mode::Izx | Mode::Izy | Mode::Rel => 2,
            Mode::Abs | Mode::Abx | Mode::Aby | Mode::Ind => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[rustfmt::skip]
pub enum Mnem {
    Adc, And, Asl, Bcc, Bcs, Beq, Bit, Bmi, Bne, Bpl, Brk, Bvc, Bvs, Clc, Cld, Cli, Clv, Cmp, Cpx, Cpy,
    Dec, Dex, Dey, Eor, Inc, Inx, Iny, Jmp, Jsr, Lda, Ldx, Ldy, Lsr, Nop, Ora, Pha, Php, Pla, Plp, Rol,
    Ror, Rti, Rts, Sbc, Sec, Sed, Sei, Sta, Stx, Sty, Tax, Tay, Tsx, Txa, Txs, Tya,
    // nieudokumentowane
    Slo, Rla, Sre, Rra, Sax, Lax, Dcp, Isc, Anc, Alr, Arr, Axs, Xaa, Ahx, Shy, Shx, Tas, Las, Kil,
}

impl Mnem {
    pub fn name(self) -> &'static str {
        use Mnem::*;
        match self {
            Adc => "ADC", And => "AND", Asl => "ASL", Bcc => "BCC", Bcs => "BCS", Beq => "BEQ", Bit => "BIT",
            Bmi => "BMI", Bne => "BNE", Bpl => "BPL", Brk => "BRK", Bvc => "BVC", Bvs => "BVS", Clc => "CLC",
            Cld => "CLD", Cli => "CLI", Clv => "CLV", Cmp => "CMP", Cpx => "CPX", Cpy => "CPY", Dec => "DEC",
            Dex => "DEX", Dey => "DEY", Eor => "EOR", Inc => "INC", Inx => "INX", Iny => "INY", Jmp => "JMP",
            Jsr => "JSR", Lda => "LDA", Ldx => "LDX", Ldy => "LDY", Lsr => "LSR", Nop => "NOP", Ora => "ORA",
            Pha => "PHA", Php => "PHP", Pla => "PLA", Plp => "PLP", Rol => "ROL", Ror => "ROR", Rti => "RTI",
            Rts => "RTS", Sbc => "SBC", Sec => "SEC", Sed => "SED", Sei => "SEI", Sta => "STA", Stx => "STX",
            Sty => "STY", Tax => "TAX", Tay => "TAY", Tsx => "TSX", Txa => "TXA", Txs => "TXS", Tya => "TYA",
            Slo => "SLO", Rla => "RLA", Sre => "SRE", Rra => "RRA", Sax => "SAX", Lax => "LAX", Dcp => "DCP",
            Isc => "ISC", Anc => "ANC", Alr => "ALR", Arr => "ARR", Axs => "AXS", Xaa => "XAA", Ahx => "AHX",
            Shy => "SHY", Shx => "SHX", Tas => "TAS", Las => "LAS", Kil => "KIL",
        }
    }

    pub fn is_branch(self) -> bool {
        use Mnem::*;
        matches!(self, Bcc | Bcs | Beq | Bmi | Bne | Bpl | Bvc | Bvs)
    }

    /// Rozkazy, które czytają pamięć pod adresem efektywnym.
    pub fn reads_mem(self) -> bool {
        use Mnem::*;
        matches!(
            self,
            Adc | And | Bit | Cmp | Cpx | Cpy | Eor | Lda | Ldx | Ldy | Ora | Sbc | Lax | Nop | Las
                | Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc
        )
    }

    /// Rozkazy, które zapisują pamięć pod adresem efektywnym.
    pub fn writes_mem(self) -> bool {
        use Mnem::*;
        matches!(
            self,
            Sta | Stx | Sty | Sax | Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc | Ahx | Shy | Shx | Tas
        )
    }

    pub fn is_rmw(self) -> bool {
        use Mnem::*;
        matches!(self, Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc)
    }

    /// Rozkazy oficjalne i stabilne nieudokumentowane (tłumaczone przez tłumacza).
    pub fn is_stable(self) -> bool {
        use Mnem::*;
        !matches!(self, Xaa | Ahx | Shy | Shx | Tas | Las | Kil)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub mnem: Mnem,
    pub mode: Mode,
    /// Liczba cykli bez kar.
    pub cycles: u8,
    /// +1 cykl przy przekroczeniu strony (odczyty indeksowane).
    pub page: bool,
    pub official: bool,
}

pub const fn op(mnem: Mnem, mode: Mode, cycles: u8, page: bool, official: bool) -> Op {
    Op { mnem, mode, cycles, page, official }
}

/// Tablica 256 rozkazów.
pub fn table() -> &'static [Op; 256] {
    &TABLE
}

pub fn decode(opcode: u8) -> Op {
    TABLE[opcode as usize]
}

use Mnem::*;
use Mode::*;

macro_rules! o {
    ($m:ident, $mode:ident, $c:expr) => {
        op($m, $mode, $c, false, true)
    };
    ($m:ident, $mode:ident, $c:expr, p) => {
        op($m, $mode, $c, true, true)
    };
    ($m:ident, $mode:ident, $c:expr, u) => {
        op($m, $mode, $c, false, false)
    };
    ($m:ident, $mode:ident, $c:expr, pu) => {
        op($m, $mode, $c, true, false)
    };
}

#[rustfmt::skip]
static TABLE: [Op; 256] = [
    // 0x00
    o!(Brk,Imp,7), o!(Ora,Izx,6), o!(Kil,Imp,2,u), o!(Slo,Izx,8,u), o!(Nop,Zp,3,u), o!(Ora,Zp,3), o!(Asl,Zp,5), o!(Slo,Zp,5,u),
    o!(Php,Imp,3), o!(Ora,Imm,2), o!(Asl,Acc,2), o!(Anc,Imm,2,u), o!(Nop,Abs,4,u), o!(Ora,Abs,4), o!(Asl,Abs,6), o!(Slo,Abs,6,u),
    // 0x10
    o!(Bpl,Rel,2), o!(Ora,Izy,5,p), o!(Kil,Imp,2,u), o!(Slo,Izy,8,u), o!(Nop,Zpx,4,u), o!(Ora,Zpx,4), o!(Asl,Zpx,6), o!(Slo,Zpx,6,u),
    o!(Clc,Imp,2), o!(Ora,Aby,4,p), o!(Nop,Imp,2,u), o!(Slo,Aby,7,u), o!(Nop,Abx,4,pu), o!(Ora,Abx,4,p), o!(Asl,Abx,7), o!(Slo,Abx,7,u),
    // 0x20
    o!(Jsr,Abs,6), o!(And,Izx,6), o!(Kil,Imp,2,u), o!(Rla,Izx,8,u), o!(Bit,Zp,3), o!(And,Zp,3), o!(Rol,Zp,5), o!(Rla,Zp,5,u),
    o!(Plp,Imp,4), o!(And,Imm,2), o!(Rol,Acc,2), o!(Anc,Imm,2,u), o!(Bit,Abs,4), o!(And,Abs,4), o!(Rol,Abs,6), o!(Rla,Abs,6,u),
    // 0x30
    o!(Bmi,Rel,2), o!(And,Izy,5,p), o!(Kil,Imp,2,u), o!(Rla,Izy,8,u), o!(Nop,Zpx,4,u), o!(And,Zpx,4), o!(Rol,Zpx,6), o!(Rla,Zpx,6,u),
    o!(Sec,Imp,2), o!(And,Aby,4,p), o!(Nop,Imp,2,u), o!(Rla,Aby,7,u), o!(Nop,Abx,4,pu), o!(And,Abx,4,p), o!(Rol,Abx,7), o!(Rla,Abx,7,u),
    // 0x40
    o!(Rti,Imp,6), o!(Eor,Izx,6), o!(Kil,Imp,2,u), o!(Sre,Izx,8,u), o!(Nop,Zp,3,u), o!(Eor,Zp,3), o!(Lsr,Zp,5), o!(Sre,Zp,5,u),
    o!(Pha,Imp,3), o!(Eor,Imm,2), o!(Lsr,Acc,2), o!(Alr,Imm,2,u), o!(Jmp,Abs,3), o!(Eor,Abs,4), o!(Lsr,Abs,6), o!(Sre,Abs,6,u),
    // 0x50
    o!(Bvc,Rel,2), o!(Eor,Izy,5,p), o!(Kil,Imp,2,u), o!(Sre,Izy,8,u), o!(Nop,Zpx,4,u), o!(Eor,Zpx,4), o!(Lsr,Zpx,6), o!(Sre,Zpx,6,u),
    o!(Cli,Imp,2), o!(Eor,Aby,4,p), o!(Nop,Imp,2,u), o!(Sre,Aby,7,u), o!(Nop,Abx,4,pu), o!(Eor,Abx,4,p), o!(Lsr,Abx,7), o!(Sre,Abx,7,u),
    // 0x60
    o!(Rts,Imp,6), o!(Adc,Izx,6), o!(Kil,Imp,2,u), o!(Rra,Izx,8,u), o!(Nop,Zp,3,u), o!(Adc,Zp,3), o!(Ror,Zp,5), o!(Rra,Zp,5,u),
    o!(Pla,Imp,4), o!(Adc,Imm,2), o!(Ror,Acc,2), o!(Arr,Imm,2,u), o!(Jmp,Ind,5), o!(Adc,Abs,4), o!(Ror,Abs,6), o!(Rra,Abs,6,u),
    // 0x70
    o!(Bvs,Rel,2), o!(Adc,Izy,5,p), o!(Kil,Imp,2,u), o!(Rra,Izy,8,u), o!(Nop,Zpx,4,u), o!(Adc,Zpx,4), o!(Ror,Zpx,6), o!(Rra,Zpx,6,u),
    o!(Sei,Imp,2), o!(Adc,Aby,4,p), o!(Nop,Imp,2,u), o!(Rra,Aby,7,u), o!(Nop,Abx,4,pu), o!(Adc,Abx,4,p), o!(Ror,Abx,7), o!(Rra,Abx,7,u),
    // 0x80
    o!(Nop,Imm,2,u), o!(Sta,Izx,6), o!(Nop,Imm,2,u), o!(Sax,Izx,6,u), o!(Sty,Zp,3), o!(Sta,Zp,3), o!(Stx,Zp,3), o!(Sax,Zp,3,u),
    o!(Dey,Imp,2), o!(Nop,Imm,2,u), o!(Txa,Imp,2), o!(Xaa,Imm,2,u), o!(Sty,Abs,4), o!(Sta,Abs,4), o!(Stx,Abs,4), o!(Sax,Abs,4,u),
    // 0x90
    o!(Bcc,Rel,2), o!(Sta,Izy,6), o!(Kil,Imp,2,u), o!(Ahx,Izy,6,u), o!(Sty,Zpx,4), o!(Sta,Zpx,4), o!(Stx,Zpy,4), o!(Sax,Zpy,4,u),
    o!(Tya,Imp,2), o!(Sta,Aby,5), o!(Txs,Imp,2), o!(Tas,Aby,5,u), o!(Shy,Abx,5,u), o!(Sta,Abx,5), o!(Shx,Aby,5,u), o!(Ahx,Aby,5,u),
    // 0xA0
    o!(Ldy,Imm,2), o!(Lda,Izx,6), o!(Ldx,Imm,2), o!(Lax,Izx,6,u), o!(Ldy,Zp,3), o!(Lda,Zp,3), o!(Ldx,Zp,3), o!(Lax,Zp,3,u),
    o!(Tay,Imp,2), o!(Lda,Imm,2), o!(Tax,Imp,2), o!(Lax,Imm,2,u), o!(Ldy,Abs,4), o!(Lda,Abs,4), o!(Ldx,Abs,4), o!(Lax,Abs,4,u),
    // 0xB0
    o!(Bcs,Rel,2), o!(Lda,Izy,5,p), o!(Kil,Imp,2,u), o!(Lax,Izy,5,pu), o!(Ldy,Zpx,4), o!(Lda,Zpx,4), o!(Ldx,Zpy,4), o!(Lax,Zpy,4,u),
    o!(Clv,Imp,2), o!(Lda,Aby,4,p), o!(Tsx,Imp,2), o!(Las,Aby,4,pu), o!(Ldy,Abx,4,p), o!(Lda,Abx,4,p), o!(Ldx,Aby,4,p), o!(Lax,Aby,4,pu),
    // 0xC0
    o!(Cpy,Imm,2), o!(Cmp,Izx,6), o!(Nop,Imm,2,u), o!(Dcp,Izx,8,u), o!(Cpy,Zp,3), o!(Cmp,Zp,3), o!(Dec,Zp,5), o!(Dcp,Zp,5,u),
    o!(Iny,Imp,2), o!(Cmp,Imm,2), o!(Dex,Imp,2), o!(Axs,Imm,2,u), o!(Cpy,Abs,4), o!(Cmp,Abs,4), o!(Dec,Abs,6), o!(Dcp,Abs,6,u),
    // 0xD0
    o!(Bne,Rel,2), o!(Cmp,Izy,5,p), o!(Kil,Imp,2,u), o!(Dcp,Izy,8,u), o!(Nop,Zpx,4,u), o!(Cmp,Zpx,4), o!(Dec,Zpx,6), o!(Dcp,Zpx,6,u),
    o!(Cld,Imp,2), o!(Cmp,Aby,4,p), o!(Nop,Imp,2,u), o!(Dcp,Aby,7,u), o!(Nop,Abx,4,pu), o!(Cmp,Abx,4,p), o!(Dec,Abx,7), o!(Dcp,Abx,7,u),
    // 0xE0
    o!(Cpx,Imm,2), o!(Sbc,Izx,6), o!(Nop,Imm,2,u), o!(Isc,Izx,8,u), o!(Cpx,Zp,3), o!(Sbc,Zp,3), o!(Inc,Zp,5), o!(Isc,Zp,5,u),
    o!(Inx,Imp,2), o!(Sbc,Imm,2), o!(Nop,Imp,2), o!(Sbc,Imm,2,u), o!(Cpx,Abs,4), o!(Sbc,Abs,4), o!(Inc,Abs,6), o!(Isc,Abs,6,u),
    // 0xF0
    o!(Beq,Rel,2), o!(Sbc,Izy,5,p), o!(Kil,Imp,2,u), o!(Isc,Izy,8,u), o!(Nop,Zpx,4,u), o!(Sbc,Zpx,4), o!(Inc,Zpx,6), o!(Isc,Zpx,6,u),
    o!(Sed,Imp,2), o!(Sbc,Aby,4,p), o!(Nop,Imp,2,u), o!(Isc,Aby,7,u), o!(Nop,Abx,4,pu), o!(Sbc,Abx,4,p), o!(Inc,Abx,7), o!(Isc,Abx,7,u),
];

/// Tekst rozkazu (do śladów i komentarzy w wygenerowanym kodzie).
pub fn disasm(pc: u16, bytes: &[u8]) -> String {
    let o = decode(bytes[0]);
    let b1 = bytes.get(1).copied().unwrap_or(0);
    let w = u16::from_le_bytes([b1, bytes.get(2).copied().unwrap_or(0)]);
    let m = o.mnem.name();
    match o.mode {
        Imp => m.to_string(),
        Acc => format!("{m} A"),
        Imm => format!("{m} #${b1:02X}"),
        Zp => format!("{m} ${b1:02X}"),
        Zpx => format!("{m} ${b1:02X},X"),
        Zpy => format!("{m} ${b1:02X},Y"),
        Abs => format!("{m} ${w:04X}"),
        Abx => format!("{m} ${w:04X},X"),
        Aby => format!("{m} ${w:04X},Y"),
        Ind => format!("{m} (${w:04X})"),
        Izx => format!("{m} (${b1:02X},X)"),
        Izy => format!("{m} (${b1:02X}),Y"),
        Rel => format!("{m} ${:04X}", pc.wrapping_add(2).wrapping_add(b1 as i8 as u16)),
    }
}
