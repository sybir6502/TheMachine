use maszyna_asm::assemble;

fn enc(line: &str) -> Vec<u8> {
    let src = format!(" ORG $1000\n {line}\n");
    let a = assemble(&src).unwrap_or_else(|e| panic!("{line}: {e:?}"));
    let (lo, hi) = a.range().unwrap();
    assert_eq!(lo, 0x1000);
    a.image(lo, hi, 0)
}

#[test]
fn encodings() {
    let cases: &[(&str, &[u8])] = &[
        ("LDA #$41", &[0x86, 0x41]),
        ("LDA <$10", &[0x96, 0x10]),
        ("LDA $10", &[0x96, 0x10]),
        ("LDA >$10", &[0xB6, 0x00, 0x10]),
        ("LDA $1234", &[0xB6, 0x12, 0x34]),
        ("LDA ,X", &[0xA6, 0x84]),
        ("LDA 5,X", &[0xA6, 0x05]),
        ("LDA -16,Y", &[0xA6, 0x30]),
        ("LDA 100,U", &[0xA6, 0xC8, 0x64]),
        ("LDA 1000,S", &[0xA6, 0xE9, 0x03, 0xE8]),
        ("LDA [,X]", &[0xA6, 0x94]),
        ("LDA [5,X]", &[0xA6, 0x98, 0x05]),
        ("LDA [$1234]", &[0xA6, 0x9F, 0x12, 0x34]),
        ("LDD ,X++", &[0xEC, 0x81]),
        ("LDA ,-S", &[0xA6, 0xE2]),
        ("LDA B,Y", &[0xA6, 0xA5]),
        ("LDA D,X", &[0xA6, 0x8B]),
        ("LDA *,PCR", &[0xA6, 0x8C, 0xFD]),
        ("PSHS A,B,X", &[0x34, 0x16]),
        ("PULS PC,U", &[0x35, 0xC0]),
        ("PSHU S,D", &[0x36, 0x46]),
        ("TFR X,Y", &[0x1F, 0x12]),
        ("EXG A,B", &[0x1E, 0x89]),
        ("LDY #$1234", &[0x10, 0x8E, 0x12, 0x34]),
        ("CMPU #1", &[0x11, 0x83, 0x00, 0x01]),
        ("STS $2000", &[0x10, 0xFF, 0x20, 0x00]),
        ("CMPD 2,X", &[0x10, 0xA3, 0x02]),
        ("BRA *", &[0x20, 0xFE]),
        ("LBRA *", &[0x16, 0xFF, 0xFD]),
        ("LBEQ *", &[0x10, 0x27, 0xFF, 0xFC]),
        ("JMP [$FFFE]", &[0x6E, 0x9F, 0xFF, 0xFE]),
        ("LEAX 1,X", &[0x30, 0x01]),
        ("NEG $10", &[0x00, 0x10]),
        ("CLR $1234", &[0x7F, 0x12, 0x34]),
        ("INC 2,X", &[0x6C, 0x02]),
        ("SWI2", &[0x10, 0x3F]),
        ("ANDCC #$FE", &[0x1C, 0xFE]),
        ("FCB 1,'A',\"hi\",-1", &[1, 0x41, b'h', b'i', 0xFF]),
        ("FDB $1234,2", &[0x12, 0x34, 0, 2]),
        ("FCC \"a;b\"", b"a;b"),
        ("FCC /a b/", b"a b"),
        ("LDA #'A'-10+(2*3)", &[0x86, 0x41 - 10 + 6]),
    ];
    for (line, bytes) in cases {
        assert_eq!(&enc(line), bytes, "{line}");
    }
}

#[test]
fn forward_references_and_labels() {
    let a = assemble(
        "
        ORG $2000
START:  LDX DATA        ; odwołanie w przód -> rozszerzony
        BNE START
        LDA <DATA2
        BRA END
DATA    FDB $1234
DATA2   EQU $40
END     RTS
        END START
",
    )
    .unwrap();
    assert_eq!(a.image(0x2000, 0x2003, 0), vec![0xBE, 0x20, 0x09, 0x26]);
    assert_eq!(a.symbol("end"), Some(0x200B));
    assert_eq!(a.entry, Some(0x2000));
}

#[test]
fn errors_are_reported() {
    let e = assemble(" ORG 0\n FOO #1\n BRA NOWHERE\n LDA #300\n").err().unwrap();
    let lines: Vec<usize> = e.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![2, 3, 4]);
}

#[test]
fn duplicate_labels_are_errors() {
    let e = assemble(" ORG 0\nA NOP\nB NOP\nA NOP\n BRA A\n").err().unwrap();
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].line, 4);
    assert!(e[0].msg.contains("ponownie"), "{}", e[0].msg);
}
