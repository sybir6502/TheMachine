//! Testy procesora: programy asemblowane `maszyna-asm`, uruchamiane na płaskiej pamięci.
//! Program kończy się bajtem $01 (nieprawidłowy kod), co zatrzymuje CPU.

use maszyna_core::bus::FlatBus;
use maszyna_core::cpu::{cc, Cpu, CpuState};

struct Run {
    cpu: Cpu,
    mem: Box<[u8; 0x10000]>,
}

fn load(src: &str) -> Run {
    let full = format!(" ORG $1000\n{src}\n FCB $01 ; HALT\n");
    let asm = maszyna_asm::assemble(&full).unwrap_or_else(|e| panic!("{e:?}\n{full}"));
    let mut mem = Box::new([0u8; 0x10000]);
    for (i, b) in asm.mem.iter().enumerate() {
        if let Some(b) = b {
            mem[i] = *b;
        }
    }
    if asm.mem[0xFFFE].is_none() {
        mem[0xFFFE] = 0x10;
        mem[0xFFFF] = 0x00;
    }
    let mut cpu = Cpu::new();
    cpu.reset(&mut FlatBus(&mut mem));
    Run { cpu, mem }
}

impl Run {
    fn run(&mut self) -> &mut Self {
        for _ in 0..1_000_000 {
            self.cpu.step(&mut FlatBus(&mut self.mem));
            if self.cpu.is_halted() {
                return self;
            }
        }
        panic!("program się nie zakończył, PC={:04X}", self.cpu.r.pc);
    }
    fn step(&mut self) -> u32 {
        self.cpu.step(&mut FlatBus(&mut self.mem))
    }
    fn m16(&self, a: usize) -> u16 {
        u16::from_be_bytes([self.mem[a], self.mem[a + 1]])
    }
}

fn run(src: &str) -> Run {
    let mut r = load(src);
    r.run();
    r
}

#[test]
fn load_store_and_flags() {
    let r = run("
        LDS #$8000
        LDA #$80
        STA $2000
        LDB #0
        LDX #$1234
        STX $2001
        LDD #$BEEF
        STD $2003
    ");
    assert_eq!(r.mem[0x2000], 0x80);
    assert_eq!(r.m16(0x2001), 0x1234);
    assert_eq!(r.m16(0x2003), 0xBEEF);
    assert_eq!(r.cpu.r.d(), 0xBEEF);
    assert_ne!(r.cpu.r.cc & cc::N, 0);
}

#[test]
fn add_sub_flags() {
    let r = run(" LDA #$7F\n ADDA #1");
    assert_eq!(r.cpu.r.a, 0x80);
    assert_eq!(r.cpu.r.cc & (cc::V | cc::N | cc::H | cc::C | cc::Z), cc::V | cc::N | cc::H);

    let r = run(" LDA #$FF\n ADDA #1");
    assert_eq!(r.cpu.r.a, 0);
    assert_eq!(r.cpu.r.cc & (cc::Z | cc::C | cc::V), cc::Z | cc::C);

    let r = run(" LDA #$10\n SUBA #$20");
    assert_eq!(r.cpu.r.a, 0xF0);
    assert_eq!(r.cpu.r.cc & (cc::C | cc::N | cc::V), cc::C | cc::N);

    let r = run(" LDA #$80\n SUBA #1");
    assert_eq!(r.cpu.r.a, 0x7F);
    assert_eq!(r.cpu.r.cc & (cc::C | cc::V), cc::V);

    // ADC/SBC z przeniesieniem
    let r = run(" LDD #$01FF\n ADDB #1\n ADCA #0");
    assert_eq!(r.cpu.r.d(), 0x0200);
    let r = run(" LDD #$0200\n SUBB #1\n SBCA #0");
    assert_eq!(r.cpu.r.d(), 0x01FF);
}

#[test]
fn sixteen_bit_arith() {
    let r = run(" LDD #$7FFF\n ADDD #1");
    assert_eq!(r.cpu.r.d(), 0x8000);
    assert_eq!(r.cpu.r.cc & (cc::V | cc::N | cc::C), cc::V | cc::N);
    let r = run(" LDD #$1000\n SUBD #$1001");
    assert_eq!(r.cpu.r.d(), 0xFFFF);
    assert_ne!(r.cpu.r.cc & cc::C, 0);
    let r = run(" LDX #$1234\n CMPX #$1234");
    assert_ne!(r.cpu.r.cc & cc::Z, 0);
    let r = run(" LDY #5\n CMPY #6\n LDU #9\n CMPU #8\n TFR CC,A\n LDS #$4000\n CMPS #$4000");
    assert_eq!(r.cpu.r.a & (cc::C | cc::Z), 0); // CMPU 9-8: C=0
    assert_ne!(r.cpu.r.cc & cc::Z, 0);
    let r = run(" LDD #$8000\n CMPD #$7FFF");
    assert_ne!(r.cpu.r.cc & cc::V, 0);
}

#[test]
fn daa_mul_sex_abx() {
    let r = run(" LDA #$19\n ADDA #$28\n DAA");
    assert_eq!(r.cpu.r.a, 0x47);
    let r = run(" LDA #$99\n ADDA #$01\n DAA");
    assert_eq!(r.cpu.r.a, 0x00);
    assert_ne!(r.cpu.r.cc & cc::C, 0);
    let r = run(" LDA #$38\n ADDA #$45\n DAA");
    assert_eq!(r.cpu.r.a, 0x83);

    let r = run(" LDA #200\n LDB #100\n MUL");
    assert_eq!(r.cpu.r.d(), 20000);
    assert_eq!(r.cpu.r.cc & cc::C, 0); // bit 7 B = $20 & $80 = 0
    let r = run(" LDA #$FF\n LDB #$FF\n MUL");
    assert_eq!(r.cpu.r.d(), 0xFE01);

    let r = run(" LDB #$85\n SEX");
    assert_eq!(r.cpu.r.d(), 0xFF85);
    let r = run(" LDX #$10FF\n LDB #$02\n ABX");
    assert_eq!(r.cpu.r.x, 0x1101);
}

#[test]
fn unary_ops() {
    let r = run(" LDA #1\n NEGA");
    assert_eq!(r.cpu.r.a, 0xFF);
    assert_ne!(r.cpu.r.cc & cc::C, 0);
    let r = run(" LDA #$55\n COMA");
    assert_eq!(r.cpu.r.a, 0xAA);
    let r = run(" LDA #$81\n LSRA");
    assert_eq!(r.cpu.r.a, 0x40);
    assert_ne!(r.cpu.r.cc & cc::C, 0);
    let r = run(" LDA #$81\n ASRA");
    assert_eq!(r.cpu.r.a, 0xC0);
    let r = run(" ORCC #1\n LDA #$80\n ROLA");
    assert_eq!(r.cpu.r.a, 0x01);
    assert_ne!(r.cpu.r.cc & (cc::C | cc::V), 0);
    let r = run(" ORCC #1\n LDA #$02\n RORA");
    assert_eq!(r.cpu.r.a, 0x81);
    let r = run(" LDB #$40\n ASLB");
    assert_eq!(r.cpu.r.b, 0x80);
    assert_ne!(r.cpu.r.cc & cc::V, 0);
    let r = run(" LDA #$80\n DECA");
    assert_eq!(r.cpu.r.a, 0x7F);
    assert_ne!(r.cpu.r.cc & cc::V, 0);
    let r = run(" LDA #5\n STA $2000\n INC $2000\n INC $2000\n NEG $2000\n TST $2000");
    assert_eq!(r.mem[0x2000], 0xF9);
    assert_ne!(r.cpu.r.cc & cc::N, 0);
    let r = run(" LDA #5\n STA $2000\n CLR $2000\n CLRB");
    assert_eq!(r.mem[0x2000], 0);
    assert_ne!(r.cpu.r.cc & cc::Z, 0);
}

#[test]
fn indexed_modes() {
    let r = run("
        LDX #DATA
        LDA ,X+         ; 1
        LDB ,X+         ; 2
        STD $2000
        LDD ,X++        ; 3,4
        STD $2002
        LDA ,-X         ; 4
        STA $2004
        LDD ,--X        ; 2,3? X = DATA+1 -> 2,3
        STD $2005
        LDX #DATA
        LDA 5,X         ; 6 (5-bit)
        STA $2007
        LDA -1,Y        ; Y = 0 -> $FFFF
        LDY #DATA+100
        LDA -97,Y       ; 4 (8-bit)
        STA $2008
        LDU #DATA-1000
        LDA 1007,U      ; 8 (16-bit)
        STA $2009
        LDB #2
        LDA B,X         ; 3
        STA $200A
        LDA #-1
        LDA A,Y         ; DATA+99 -> ? (A=$FF -> -1) DATA+99 = 0
        STA $200B
        LDD #3
        LDA D,X         ; 4
        STA $200C
        LDA DATA+7,PCR  ; 8
        STA $200D
        LDX #PTR
        LDA [,X]        ; DATA[0] = 1
        STA $200E
        LDA [PTR]       ; 1
        STA $200F
        LDA [2,X]       ; PTR+2 -> DATA+4 = 5
        STA $2010
        LEAX 10,X
        LEAY -1,X
        STY $2011
        BRA SKIP
DATA    FCB 1,2,3,4,5,6,7,8
PTR     FDB DATA, DATA+4
SKIP    NOP
    ");
    let d = &r.mem[0x2000..0x2011];
    assert_eq!(d, &[1, 2, 3, 4, 4, 2, 3, 6, 4, 8, 3, 0, 4, 8, 1, 1, 5]);
    // LEAX 10,X ; LEAY -1,X  ->  PTR+9
    assert_eq!(r.cpu.r.y, r.cpu.r.x - 1);
}

#[test]
fn stack_order_and_tfr() {
    let r = run("
        LDS #$3000
        LDU #$4000
        LDD #$1122
        LDX #$3344
        LDY #$5566
        ANDCC #0
        PSHS A,B,X,Y,U,CC,DP
        PULU A          ; nic istotnego
        LDA #0
        CLRB
        PULS CC,A,B,DP,X,Y,U
        PSHU D,X
        TFR X,D
        EXG A,B
        TFR S,Y
    ");
    // PSHS odkłada od PC do CC: U, Y, X, DP, B, A, CC (CC na szczycie)
    assert_eq!(r.m16(0x3000 - 2), 0x4000); // U
    assert_eq!(r.m16(0x3000 - 4), 0x5566); // Y
    assert_eq!(r.m16(0x3000 - 6), 0x3344); // X
    assert_eq!(r.mem[0x3000 - 7], 0x00); // DP
    assert_eq!(r.mem[0x3000 - 8], 0x22); // B
    assert_eq!(r.mem[0x3000 - 9], 0x11); // A
    assert_eq!(r.cpu.r.s, 0x3000);
    assert_eq!(r.cpu.r.x, 0x3344);
    assert_eq!(r.cpu.r.d(), 0x4433);
    assert_eq!(r.cpu.r.y, 0x3000);
    assert_eq!(r.cpu.r.u, 0x4000 - 4); // PULS przywraca U, PSHU D,X odkłada 4 bajty
}

#[test]
fn subroutines_and_branches() {
    let r = run("
        LDS #$8000
        CLRA
        BSR INCA1
        JSR INCA1
        LBSR INCA1
        LDX #INCA1
        JSR ,X
        CMPA #4
        LBNE BAD
        LDB #-5
        CMPB #3
        BGE BAD         ; -5 < 3 ze znakiem
        CMPB #3
        BLS BAD         ; $FB > 3 bez znaku
        LDB #$AA
        BRA DONE
BAD     LDB #$EE
        BRA DONE
INCA1   INCA
        RTS
DONE    NOP
    ");
    assert_eq!(r.cpu.r.a, 4);
    assert_eq!(r.cpu.r.b, 0xAA);
    assert_eq!(r.cpu.r.s, 0x8000);
}

#[test]
fn swi_and_rti() {
    let r = run("
        LDS #$8000
        LDX #HANDLER
        STX $FFFA
        LDA #1
        SWI
        STA $2000
        BRA END
HANDLER LDA #$42
        STA 1,S         ; zmień zapamiętane A
        RTI
END     NOP
    ");
    assert_eq!(r.mem[0x2000], 0x42);
    assert_eq!(r.cpu.r.s, 0x8000);
}

#[test]
fn irq_firq_and_cwai() {
    let mut r = load("
        LDS #$8000
        LDX #IRQH
        STX $FFF8
        LDX #FIRQH
        STX $FFF6
        ANDCC #$AF      ; włącz IRQ i FIRQ
LOOP    LDA $2000
        CMPA #2
        BNE LOOP
        CWAI #$EF
        BRA END
IRQH    INC $2000
        RTI
FIRQH   INC $2000
        RTI
END     NOP
    ");
    for _ in 0..20 {
        r.step();
    }
    r.cpu.set_irq(true);
    r.step(); // wejście w IRQ
    r.cpu.set_irq(false);
    assert_eq!(r.cpu.r.s, 0x8000 - 12);
    for _ in 0..10 {
        r.step();
    }
    r.cpu.set_firq(true);
    r.step();
    r.cpu.set_firq(false);
    assert_eq!(r.cpu.r.s, 0x8000 - 3); // FIRQ odkłada tylko PC i CC
    for _ in 0..30 {
        r.step();
    }
    assert_eq!(r.cpu.state, CpuState::Cwai);
    r.cpu.set_irq(true);
    r.step();
    r.cpu.set_irq(false);
    r.run();
    assert_eq!(r.mem[0x2000], 3);
    assert_eq!(r.cpu.r.s, 0x8000);
}

#[test]
fn nmi_requires_lds() {
    let mut r = load("
        LDX #NMIH
        STX $FFFC
        NOP
        NOP
        LDS #$8000
        NOP
        NOP
        BRA END
NMIH    LDB #$77
        STB $2000
        RTI
END     NOP
    ");
    r.step();
    r.step();
    r.cpu.nmi();
    r.step(); // NOP – NMI jeszcze nieuzbrojone
    assert_eq!(r.mem[0x2000], 0);
    r.run();
    assert_eq!(r.mem[0x2000], 0x77);
    assert_eq!(r.cpu.r.b, 0); // RTI przywrócił B
}

#[test]
fn sieve_of_eratosthenes() {
    // Liczba liczb pierwszych < 2000 = 303
    let r = run("
N       EQU 2000
FLAGS   EQU $4000
        LDS #$8000
        LDX #FLAGS
        LDD #N
CLR1    CLR ,X+
        SUBD #1
        BNE CLR1
        LDY #0          ; licznik
        LDD #2
OUTER   STD CUR
        LDX #FLAGS
        LDD CUR
        LEAX D,X
        TST ,X
        BNE NEXT
        LEAY 1,Y
        LDD CUR
        ADDD CUR
MARK    CMPD #N
        BHS NEXT
        LDX #FLAGS
        LEAX D,X
        INC ,X
        ADDD CUR
        BRA MARK
NEXT    LDD CUR
        ADDD #1
        CMPD #N
        BLO OUTER
        STY RESULT
        BRA END
CUR     FDB 0
RESULT  FDB 0
END     NOP
    ");
    assert_eq!(r.cpu.r.y, 303);
}

#[test]
fn cycle_counts() {
    let mut r = load(" NOP\n LDA #1\n LDX $2000\n LDA ,X\n LDA [,X]\n PSHS A,B,X\n MUL\n JSR $1100");
    let cycles: Vec<u32> = (0..8).map(|_| r.step()).collect();
    assert_eq!(cycles, vec![2, 2, 6, 4, 7, 9, 11, 8]);
}
