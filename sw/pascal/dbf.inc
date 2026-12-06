(* dbf.inc - pliki .DBF (dBASE III/IV) dla Pascala Maszyny, zgodne z programem BAZA.
  Dolaczanie: {$I dbf.inc}

  Pola: C - napis, N - liczba (tekst wyrownany do prawej), D - data RRRRMMDD,
  L - logiczna T/F. Rekordy numerowane od 1; rekord usuniety ma znacznik '*'.

  Tworzenie:   DbNowa(db); DbPole(db, 'ZNAK', 'C', 12, 0); ...; DbUtworz(db, 'LOG.DBF')
  Otwieranie:  if DbOtworz(db, 'LOG.DBF') then ...
  Rekordy:     DbIdz(db, n); s := DbCzytaj(db, 'ZNAK'); DbUstaw(db, 'ZNAK', 'SP5XYZ');
               DbDopisz(db) - nowy pusty rekord na koncu (staje sie biezacym)
  Zmiany biezacego rekordu sa zapisywane przy DbIdz, DbDopisz, DbZapisz i DbZamknij. *)

const
  DbMaxPol = 32;
  DbMaxRek = 1023;

type
  TDbPole = record
    nazwa: string[10];
    typ: char;
    dl, dec, ofs: integer;
  end;
  TDbf = record
    f: file;
    otwarty, zmieniony: boolean;
    ilePol: integer;
    pola: array[1..DbMaxPol] of TDbPole;
    liczba: integer;          { liczba rekordow }
    dlNagl, dlRek: integer;
    nr: integer;              { biezacy rekord (0 = brak) }
    rek: array[0..DbMaxRek] of char;
  end;

var
  DbBlad: string[60];         { opis ostatniego bledu DbOtworz/DbUtworz }

function DbWielkie(s: string): string;
var i: integer;
begin
  for i := 1 to length(s) do s[i] := upcase(s[i]);
  DbWielkie := s
end;

function DbBezSpacji(s: string): string;
var a, b: integer;
begin
  a := 1;
  b := length(s);
  while (b > 0) and (s[b] = ' ') do dec(b);
  while (a <= b) and (s[a] = ' ') do inc(a);
  if (a > 1) or (b < length(s)) then s := copy(s, a, b - a + 1);
  DbBezSpacji := s
end;

{ numer pola o danej nazwie (0 - brak) }
function DbNrPola(var db: TDbf; nazwa: string): integer;
var i, proba: integer;
begin
  DbNrPola := 0;
  for proba := 1 to 2 do begin
    for i := 1 to db.ilePol do
      if db.pola[i].nazwa = nazwa then begin DbNrPola := i; exit end;
    nazwa := DbWielkie(nazwa)       { nazwa malymi literami: druga proba }
  end
end;

procedure DbNowa(var db: TDbf);
begin
  db.otwarty := false;
  db.ilePol := 0;
  db.dlRek := 1
end;

procedure DbPole(var db: TDbf; nazwa: string; typ: char; dl, dec: integer);
begin
  if db.ilePol < DbMaxPol then begin
    inc(db.ilePol);
    typ := upcase(typ);
    if typ = 'D' then dl := 8;
    if typ = 'L' then dl := 1;
    if typ <> 'N' then dec := 0;
    db.pola[db.ilePol].nazwa := DbWielkie(copy(nazwa, 1, 10));
    db.pola[db.ilePol].typ := typ;
    db.pola[db.ilePol].dl := dl;
    db.pola[db.ilePol].dec := dec;
    db.pola[db.ilePol].ofs := db.dlRek;
    db.dlRek := db.dlRek + dl
  end
end;

{ naglowek: data zmiany (z zegara Maszyny) i liczba rekordow }
procedure DbZapiszNaglowek(var db: TDbf);
var b: array[0..7] of byte; r, m, d, dt: integer;
begin
  getdate(r, m, d, dt);
  b[0] := 3; b[1] := r - 1900; b[2] := m; b[3] := d;
  b[4] := lo(db.liczba); b[5] := hi(db.liczba); b[6] := 0; b[7] := 0;
  longseek(db.f, 0, 0, 0);
  blockwrite(db.f, b, 8)
end;

procedure DbZapisz(var db: TDbf);
var z: char;
begin
  if db.otwarty and db.zmieniony and (db.nr > 0) then begin
    longseek(db.f, db.nr - 1, db.dlRek, db.dlNagl);
    blockwrite(db.f, db.rek, db.dlRek);
    if db.nr = db.liczba then begin
      z := #26;              { znak konca pliku za ostatnim rekordem }
      blockwrite(db.f, z, 1)
    end;
    db.zmieniony := false
  end
end;

function DbUtworz(var db: TDbf; nazwa: string): boolean;
var
  b: array[0..31] of byte;
  i, j: integer;
  z: char;
begin
  DbUtworz := false;
  assign(db.f, nazwa);
  {$I-} rewrite(db.f, 1); {$I+}
  if ioresult <> 0 then begin DbBlad := 'nie mozna utworzyc ' + nazwa; exit end;
  db.otwarty := true;
  db.liczba := 0;
  db.nr := 0;
  db.zmieniony := false;
  db.dlNagl := 32 * db.ilePol + 33;
  fillchar(b, 32, 0);
  b[8] := lo(db.dlNagl); b[9] := hi(db.dlNagl);
  b[10] := lo(db.dlRek); b[11] := hi(db.dlRek);
  blockwrite(db.f, b, 32);
  for i := 1 to db.ilePol do begin
    fillchar(b, 32, 0);
    for j := 1 to length(db.pola[i].nazwa) do b[j - 1] := ord(db.pola[i].nazwa[j]);
    b[11] := ord(db.pola[i].typ);
    b[16] := db.pola[i].dl;
    b[17] := db.pola[i].dec;
    blockwrite(db.f, b, 32)
  end;
  z := #13; blockwrite(db.f, z, 1);
  z := #26; blockwrite(db.f, z, 1);
  DbZapiszNaglowek(db);
  DbUtworz := true
end;

function DbOtworz(var db: TDbf; nazwa: string): boolean;
var
  b: array[0..31] of byte;
  i, ofs: integer;
begin
  DbOtworz := false;
  db.otwarty := false;
  assign(db.f, nazwa);
  {$I-} reset(db.f, 1); {$I+}
  if ioresult <> 0 then begin DbBlad := 'brak pliku ' + nazwa; exit end;
  blockread(db.f, b, 32);
  if (b[0] and 7) <> 3 then begin DbBlad := nazwa + ' to nie plik .DBF'; close(db.f); exit end;
  if (b[6] <> 0) or (b[7] <> 0) or (b[5] > 127) then begin
    DbBlad := 'za duzo rekordow'; close(db.f); exit
  end;
  db.liczba := b[4] + 256 * b[5];
  db.dlNagl := b[8] + 256 * b[9];
  db.dlRek := b[10] + 256 * b[11];
  if db.dlRek > DbMaxRek + 1 then begin DbBlad := 'za dlugi rekord'; close(db.f); exit end;
  db.ilePol := 0;
  ofs := 1;
  repeat
    blockread(db.f, b, 1);
    if b[0] <> 13 then begin
      blockread(db.f, b[1], 31);
      if db.ilePol < DbMaxPol then begin
        inc(db.ilePol);
        with db.pola[db.ilePol] do begin
          nazwa := '';
          i := 0;
          while (i < 11) and (b[i] <> 0) do begin nazwa := nazwa + chr(b[i]); inc(i) end;
          typ := chr(b[11]);
          dl := b[16];
          dec := b[17];
          if typ = 'C' then dl := dl + 256 * dec;   { dlugie pola C (dBASE) }
          if typ = 'C' then dec := 0
        end;
        db.pola[db.ilePol].ofs := ofs;
        ofs := ofs + db.pola[db.ilePol].dl
      end
    end
  until (b[0] = 13) or eof(db.f);
  db.otwarty := true;
  db.zmieniony := false;
  db.nr := 0;
  DbOtworz := true
end;

procedure DbZamknij(var db: TDbf);
begin
  if db.otwarty then begin
    DbZapisz(db);
    DbZapiszNaglowek(db);
    close(db.f);
    db.otwarty := false
  end
end;

procedure DbIdz(var db: TDbf; n: integer);
begin
  DbZapisz(db);
  if (n < 1) or (n > db.liczba) then begin
    db.nr := 0;
    fillchar(db.rek, db.dlRek, ' ')
  end else begin
    db.nr := n;
    longseek(db.f, n - 1, db.dlRek, db.dlNagl);
    blockread(db.f, db.rek, db.dlRek)
  end
end;

procedure DbDopisz(var db: TDbf);
begin
  DbZapisz(db);
  inc(db.liczba);
  db.nr := db.liczba;
  fillchar(db.rek, db.dlRek, ' ');
  db.zmieniony := true;
  DbZapisz(db);
  DbZapiszNaglowek(db)
end;

function DbUsuniety(var db: TDbf): boolean;
begin
  DbUsuniety := db.rek[0] = '*'
end;

procedure DbUsun(var db: TDbf; usun: boolean);
begin
  if usun then db.rek[0] := '*' else db.rek[0] := ' ';
  db.zmieniony := true
end;

{ wartosc pola jako napis (bez spacji na poczatku i koncu) }
function DbCzytaj(var db: TDbf; nazwa: string): string;
var i, a, b: integer; s: string;
begin
  s := '';
  i := DbNrPola(db, nazwa);
  if i > 0 then begin
    a := db.pola[i].ofs;
    b := a + db.pola[i].dl - 1;
    if b - a > 254 then b := a + 254;
    while (b >= a) and (db.rek[b] = ' ') do dec(b);
    while (a <= b) and (db.rek[a] = ' ') do inc(a);
    if b >= a then begin
      s[0] := chr(b - a + 1);
      move(db.rek[a], s[1], b - a + 1)
    end
  end;
  DbCzytaj := s
end;

function DbCzytajLiczbe(var db: TDbf; nazwa: string): integer;
var s: string; v, kod: integer;
begin
  s := DbCzytaj(db, nazwa);
  if pos('.', s) > 0 then s := copy(s, 1, pos('.', s) - 1);
  val(s, v, kod);
  if kod <> 0 then v := 0;
  DbCzytajLiczbe := v
end;

{ ustawia pole: C i D - od lewej, N - do prawej; za dlugie jest obcinane }
procedure DbUstaw(var db: TDbf; nazwa, wart: string);
var i, n: integer;
begin
  i := DbNrPola(db, nazwa);
  if i = 0 then exit;
  n := db.pola[i].dl;
  if db.pola[i].typ = 'N' then wart := DbBezSpacji(wart);
  if length(wart) > n then wart := copy(wart, 1, n);
  if db.pola[i].typ = 'N' then
    while length(wart) < n do wart := ' ' + wart
  else
    while length(wart) < n do wart := wart + ' ';
  move(wart[1], db.rek[db.pola[i].ofs], n);
  db.zmieniony := true
end;

procedure DbUstawLiczbe(var db: TDbf; nazwa: string; v: integer);
var s: string; i: integer;
begin
  str(v, s);
  i := DbNrPola(db, nazwa);
  if (i > 0) and (db.pola[i].dec > 0) then
    s := s + '.' + copy('000000000000000', 1, db.pola[i].dec);
  DbUstaw(db, nazwa, s)
end;
