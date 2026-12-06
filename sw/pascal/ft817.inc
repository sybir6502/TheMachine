(* ft817.inc - sterowanie radiem Yaesu FT-817 (tez FT-818, FT-857, FT-897) przez CAT,
  przez port szeregowy AUX Maszyny ($FF54). Dolaczanie: {$I ft817.inc}

  Czestotliwosc jest napisem w MHz z kropka, np. '14.07400' (dokladnosc 10 Hz).
  Emisje: LSB, USB, CW, CWR, AM, WFM, FM, DIG, PKT.

  if CatJest then ...                     port AUX podlaczony
  CatPredkosc(Cat4800)                    predkosc portu (jak CAT RATE w menu radia)
  if CatCzytaj(mhz, emisja) then ...      odczyt czestotliwosci i emisji
  CatUstawMHz('7.074'); CatUstawEmisje('USB'); CatPTT(true); CatSMetr *)

const
  CatStatus = $FF54;
  CatDane = $FF55;
  CatSzybkosc = $FF56;
  Cat4800 = 4;
  Cat9600 = 8;
  Cat38400 = 32;
  CatCzekaj = 25;              { czas na odpowiedz radia: 25 tykniec = 0,5 s }

var
  CatOdp: array[0..4] of byte;

function CatJest: boolean;
begin
  CatJest := (mem[CatStatus] and $80) <> 0
end;

procedure CatPredkosc(kod: integer);
begin
  mem[CatSzybkosc] := kod
end;

{ polecenie: 4 bajty parametrow i kod; stare odpowiedzi sa kasowane }
procedure CatWyslij(p1, p2, p3, p4, kod: integer);
begin
  mem[CatStatus] := 1;
  mem[CatDane] := p1;
  mem[CatDane] := p2;
  mem[CatDane] := p3;
  mem[CatDane] := p4;
  mem[CatDane] := kod
end;

{ czeka na ile bajtow odpowiedzi (do CatOdp); false - radio nie odpowiada }
function CatOdbierz(ile: integer): boolean;
var n, t0: integer;
begin
  n := 0;
  t0 := mem[$FF31];
  while (n < ile) and (((mem[$FF31] - t0) and 255) < CatCzekaj) do
    if (mem[CatStatus] and 1) <> 0 then begin
      CatOdp[n] := mem[CatDane];
      inc(n)
    end;
  CatOdbierz := n = ile
end;

function CatNazwaEmisji(e: integer): string;
begin
  case e and $7F of
    0: CatNazwaEmisji := 'LSB';
    1: CatNazwaEmisji := 'USB';
    2: CatNazwaEmisji := 'CW';
    3: CatNazwaEmisji := 'CWR';
    4: CatNazwaEmisji := 'AM';
    6: CatNazwaEmisji := 'WFM';
    8: CatNazwaEmisji := 'FM';
    $0A: CatNazwaEmisji := 'DIG';
    $0C: CatNazwaEmisji := 'PKT';
  else
    CatNazwaEmisji := ''
  end
end;

function CatCzytaj(var mhz, emisja: string): boolean;
var i: integer; s: string[8];
begin
  CatCzytaj := false;
  if not CatJest then exit;
  CatWyslij(0, 0, 0, 0, $03);
  if not CatOdbierz(5) then exit;
  s := '';
  for i := 0 to 3 do
    s := s + chr(48 + CatOdp[i] shr 4) + chr(48 + CatOdp[i] and 15);
  { 8 cyfr w jednostkach 10 Hz: 3 cyfry MHz i 5 po kropce }
  mhz := copy(s, 1, 3);
  while (length(mhz) > 1) and (mhz[1] = '0') do delete(mhz, 1, 1);
  mhz := mhz + '.' + copy(s, 4, 5);
  emisja := CatNazwaEmisji(CatOdp[4]);
  CatCzytaj := true
end;

{ ustawia czestotliwosc, np. '14.074' albo '145.500'; false - zly napis }
function CatUstawMHz(mhz: string): boolean;
var c, u: string; p, i: integer; b: array[0..3] of integer;
begin
  CatUstawMHz := false;
  p := pos('.', mhz);
  if p = 0 then p := pos(',', mhz);
  if p = 0 then begin c := mhz; u := '' end
  else begin c := copy(mhz, 1, p - 1); u := copy(mhz, p + 1, 255) end;
  if (length(c) = 0) or (length(c) > 3) then exit;
  while length(c) < 3 do c := '0' + c;
  if length(u) > 5 then u := copy(u, 1, 5);
  while length(u) < 5 do u := u + '0';
  c := c + u;
  for i := 1 to 8 do
    if not (c[i] in ['0'..'9']) then exit;
  for i := 0 to 3 do
    b[i] := (ord(c[2 * i + 1]) - 48) shl 4 + ord(c[2 * i + 2]) - 48;
  CatWyslij(b[0], b[1], b[2], b[3], $01);
  CatUstawMHz := true
end;

function CatUstawEmisje(emisja: string): boolean;
var e: integer;
begin
  CatUstawEmisje := true;
  for e := 0 to 12 do
    if (CatNazwaEmisji(e) = emisja) then begin
      CatWyslij(e, 0, 0, 0, $07);
      exit
    end;
  CatUstawEmisje := false
end;

procedure CatPTT(nadawanie: boolean);
begin
  if nadawanie then CatWyslij(0, 0, 0, 0, $08) else CatWyslij(0, 0, 0, 0, $88);
  CatOdbierz(1)
end;

{ S-metr 0-15 (9 = S9, wyzej S9+10...S9+60); -1 - radio nie odpowiada }
function CatSMetr: integer;
begin
  CatWyslij(0, 0, 0, 0, $E7);
  if CatOdbierz(1) then CatSMetr := CatOdp[0] and 15 else CatSMetr := -1
end;
