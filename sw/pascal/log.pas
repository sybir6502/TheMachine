{ LOG - dziennik lacznosci krotkofalarskich dla PS/M.
  Lacznosci sa w pliku LOG.DBF (mozna go przegladac programem BAZA),
  eksport do LOG.ADI (ADIF) dla innych programow i serwisow (QRZ, LoTW, eQSL).
  Czas UTC z zegara Maszyny. Radio Yaesu FT-817 podlaczone do portu AUX (CAT)
  podaje czestotliwosc i emisje. }
program Log;

{$I dbf.inc}
{$I ft817.inc}

const
  PlikLogu = 'LOG.DBF';
  PlikKonf = 'LOG.CFG';
  PlikAdif = 'LOG.ADI';
  IlePasm = 13;
  MaxHasz = 3000;
  Pasma: array[1..IlePasm] of string[4] =
    ('160m', '80m', '60m', '40m', '30m', '20m', '17m', '15m', '12m', '10m', '6m', '2m', '70cm');

var
  db: TDbf;
  mojZnak, mojLokator: string[12];
  mhz, emisja: string[10];          { ostatnio uzywane }
  koniec: boolean;
  catPredk: string[5];              { predkosc CAT: 4800, 9600, 38400; 0 = bez CAT }
  catOk: boolean;                   { radio odpowiedzialo przy ostatniej probie }
  { skroty znakow z dziennika: szybkie sprawdzanie powtorzen (0 = usuniete) }
  skroty: array[1..MaxHasz] of integer;

function Dwie(n: integer): string;
var s: string[4];
begin
  str(n, s);
  if n < 10 then s := '0' + s;
  Dwie := s
end;

function Wielkie(s: string): string;
begin
  Wielkie := DbWielkie(DbBezSpacji(s))
end;

function ZegarUstawiony: boolean;
begin
  ZegarUstawiony := (mem[$FF32] and 1) = 1
end;

{ data RRRRMMDD i czas GGMM (UTC) }
function DataTeraz: string;
var r, m, d, dt: integer; s: string[4];
begin
  getdate(r, m, d, dt);
  str(r, s);
  DataTeraz := s + Dwie(m) + Dwie(d)
end;

function CzasTeraz: string;
var g, m, s, s100: integer;
begin
  gettime(g, m, s, s100);
  CzasTeraz := Dwie(g) + Dwie(m)
end;

function Liczba(s: string): integer;
var v, kod: integer;
begin
  val(s, v, kod);
  if kod <> 0 then v := -1;
  Liczba := v
end;

function Hasz(s: string): integer;
var i, h: integer;
begin
  h := 0;
  for i := 1 to length(s) do h := h * 31 + ord(s[i]);
  if h = 0 then h := 1;
  Hasz := h
end;

procedure WczytajHasze;
var i: integer;
begin
  if db.liczba > 50 then writeln('Wczytywanie dziennika...');
  for i := 1 to db.liczba do
    if i <= MaxHasz then begin
      DbIdz(db, i);
      if DbUsuniety(db) then skroty[i] := 0 else skroty[i] := Hasz(DbCzytaj(db, 'ZNAK'))
    end
end;

{ pasmo z czestotliwosci w MHz, np. '14.074' -> '20m' }
function Pasmo(mhz: string): string;
var p, f: integer;
begin
  p := pos('.', mhz);
  if p > 0 then mhz := copy(mhz, 1, p - 1);
  f := Liczba(mhz);
  case f of
    1: Pasmo := '160m';
    3: Pasmo := '80m';
    5: Pasmo := '60m';
    7: Pasmo := '40m';
    10: Pasmo := '30m';
    14: Pasmo := '20m';
    18: Pasmo := '17m';
    21: Pasmo := '15m';
    24: Pasmo := '12m';
    28, 29: Pasmo := '10m';
    50..54: Pasmo := '6m';
    144..147: Pasmo := '2m';
    430..439: Pasmo := '70cm';
  else
    Pasmo := ''
  end
end;

{ pytanie z wartoscia domyslna (Enter = bez zmian) }
function Pytaj(pytanie, domyslna: string): string;
var s: string;
begin
  write(pytanie);
  if domyslna <> '' then write(' [', domyslna, ']');
  write(': ');
  readln(s);
  if s = '' then s := domyslna;
  Pytaj := DbBezSpacji(s)
end;

procedure UstawZegar;
var s: string; r, m, d, g, mi: integer; ok: boolean;
begin
  repeat
    s := Pytaj('Data i godzina UTC (RRRR-MM-DD GG:MM)', '');
    r := Liczba(copy(s, 1, 4)); m := Liczba(copy(s, 6, 2)); d := Liczba(copy(s, 9, 2));
    g := Liczba(copy(s, 12, 2)); mi := Liczba(copy(s, 15, 2));
    ok := (length(s) = 16) and (r >= 2000) and (m in [1..12]) and (d in [1..31])
      and (g in [0..23]) and (mi in [0..59]);
    if not ok then writeln('Zly format, np. 2026-12-06 14:30')
  until ok;
  setdate(r, m, d);
  settime(g, mi, 0, 0)
end;

procedure ZapiszKonfiguracje;
var t: text;
begin
  assign(t, PlikKonf);
  rewrite(t);
  writeln(t, mojZnak);
  writeln(t, mojLokator);
  writeln(t, catPredk);
  close(t)
end;

{ czestotliwosc bez zbednych zer: '14.07400' -> '14.074' }
function KrotkoMHz(s: string): string;
begin
  if pos('.', s) > 0 then
    while (s[length(s)] = '0') and (length(s) - pos('.', s) > 3) do s[0] := chr(length(s) - 1);
  KrotkoMHz := s
end;

{ emisja z radia w postaci do dziennika }
function EmisjaZRadia(e: string): string;
begin
  if (e = 'LSB') or (e = 'USB') then e := 'SSB'
  else if e = 'CWR' then e := 'CW'
  else if e = 'WFM' then e := 'FM'
  else if (e = 'DIG') or (e = 'PKT') then begin
    { emisja cyfrowa: zostaje ostatnio wpisana (FT8, RTTY...), jesli byla cyfrowa }
    if (emisja <> 'SSB') and (emisja <> 'CW') and (emisja <> 'AM') and (emisja <> 'FM') then e := emisja
  end;
  EmisjaZRadia := e
end;

{ czestotliwosc i emisja z radia do mhz i emisja }
procedure CzytajRadio;
var m, e: string;
begin
  catOk := false;
  if catPredk = '0' then exit;
  if CatCzytaj(m, e) then begin
    catOk := true;
    mhz := KrotkoMHz(m);
    if e <> '' then emisja := EmisjaZRadia(e)
  end
end;

procedure UstawCat;
begin
  if catPredk = '9600' then CatPredkosc(Cat9600)
  else if catPredk = '38400' then CatPredkosc(Cat38400)
  else CatPredkosc(Cat4800)
end;

procedure Konfiguracja(zmien: boolean);
var t: text;
begin
  mojZnak := ''; mojLokator := ''; catPredk := '4800';
  assign(t, PlikKonf);
  {$I-} reset(t); {$I+}
  if ioresult = 0 then begin
    readln(t, mojZnak);
    readln(t, mojLokator);
    if not eof(t) then readln(t, catPredk);
    close(t)
  end;
  if zmien or (mojZnak = '') then begin
    mojZnak := Wielkie(Pytaj('Twoj znak', mojZnak));
    mojLokator := Wielkie(Pytaj('Twoj lokator', mojLokator));
    if CatJest then
      repeat
        catPredk := Pytaj('CAT: predkosc jak w menu radia (4800, 9600, 38400; 0 - bez CAT)', catPredk)
      until (catPredk = '0') or (catPredk = '4800') or (catPredk = '9600') or (catPredk = '38400');
    ZapiszKonfiguracje
  end;
  UstawCat
end;

procedure OtworzLog;
begin
  if not DbOtworz(db, PlikLogu) then begin
    writeln('Nowy dziennik ', PlikLogu);
    DbNowa(db);
    DbPole(db, 'DATA', 'D', 8, 0);
    DbPole(db, 'CZAS', 'C', 4, 0);
    DbPole(db, 'ZNAK', 'C', 12, 0);
    DbPole(db, 'PASMO', 'C', 5, 0);
    DbPole(db, 'MHZ', 'N', 10, 5);
    DbPole(db, 'EMISJA', 'C', 6, 0);
    DbPole(db, 'RST_N', 'C', 3, 0);
    DbPole(db, 'RST_O', 'C', 3, 0);
    DbPole(db, 'IMIE', 'C', 12, 0);
    DbPole(db, 'QTH', 'C', 20, 0);
    DbPole(db, 'LOKATOR', 'C', 6, 0);
    DbPole(db, 'UWAGI', 'C', 30, 0);
    if not DbUtworz(db, PlikLogu) then begin
      writeln(DbBlad);
      halt
    end
  end
end;

{ napis dopelniony spacjami do n znakow }
function Lewo(s: string; n: integer): string;
begin
  while length(s) < n do s := s + ' ';
  Lewo := s
end;

procedure Naglowek;
begin
  writeln('  Nr Data  UTC   Znak         Pasmo       MHz Emisja RST     Imie')
end;

{ jedna lacznosc (biezacy rekord) w jednej linii }
procedure PokazQSO;
var d, c: string[8];
begin
  d := DbCzytaj(db, 'DATA');
  c := DbCzytaj(db, 'CZAS');
  writeln(db.nr:4, ' ', copy(d, 7, 2), '.', copy(d, 5, 2), ' ', copy(c, 1, 2), ':', copy(c, 3, 2), ' ',
    Lewo(DbCzytaj(db, 'ZNAK'), 12), ' ', Lewo(DbCzytaj(db, 'PASMO'), 5), DbCzytaj(db, 'MHZ'):10, ' ',
    Lewo(DbCzytaj(db, 'EMISJA'), 6), ' ', Lewo(DbCzytaj(db, 'RST_N') + '/' + DbCzytaj(db, 'RST_O'), 7), ' ',
    DbCzytaj(db, 'IMIE'))
end;

function JestEmisja(e: string): boolean;
begin
  JestEmisja := (e = 'SSB') or (e = 'CW') or (e = 'FM') or (e = 'AM') or (e = 'FT8')
    or (e = 'FT4') or (e = 'RTTY') or (e = 'PSK31') or (e = 'PSK') or (e = 'SSTV')
    or (e = 'JT65') or (e = 'JS8') or (e = 'Q65') or (e = 'MSK144') or (e = 'OLIVIA')
    or (e = 'MFSK') or (e = 'DIG') or (e = 'PKT') or (e = 'USB') or (e = 'LSB')
    or (e = 'CWR') or (e = 'DMR') or (e = 'C4FM') or (e = 'DSTAR') or (e = 'FSK441')
end;

{ raport: 1-3 cyfry, moze byc ze znakiem (FT8: -10, +05) }
function JestRST(s: string): boolean;
var i, a: integer;
begin
  JestRST := false;
  a := 1;
  if (length(s) > 1) and (s[1] in ['+', '-']) then a := 2;
  if (length(s) - a + 1 < 1) or (length(s) - a + 1 > 3) then exit;
  for i := a to length(s) do
    if not (s[i] in ['0'..'9']) then exit;
  JestRST := true
end;

{ nowe QSO; reszta - dane w tej samej linii: emisja, MHz, raporty (nadany, odebrany)
  w dowolnej kolejnosci, a dalej uwagi; wtedy LOG o nic nie pyta }
procedure NoweQSO(znak, reszta: string);
var
  i, ile, ostatni, h, p: integer;
  data, czas, rst, rstn, rsto, imie, qth, lok, uwagi, t: string;
  szybko: boolean;
begin
  if not ZegarUstawiony then UstawZegar;
  data := DataTeraz;
  czas := CzasTeraz;
  znak := Wielkie(znak);
  if znak = '' then znak := Wielkie(Pytaj('Znak', ''));
  if znak = '' then exit;
  { wczesniejsze lacznosci z tym znakiem }
  ile := 0; ostatni := 0;
  h := Hasz(znak);
  for i := 1 to db.liczba do
    if (i > MaxHasz) or (skroty[i] = h) then begin
      DbIdz(db, i);
      if not DbUsuniety(db) and (DbCzytaj(db, 'ZNAK') = znak) then begin
        inc(ile);
        ostatni := i
      end
    end;
  imie := ''; qth := ''; lok := '';
  CzytajRadio;
  { dane podane w jednej linii }
  szybko := reszta <> '';
  rstn := ''; rsto := ''; uwagi := '';
  while reszta <> '' do begin
    p := pos(' ', reszta);
    if p = 0 then p := length(reszta) + 1;
    t := Wielkie(copy(reszta, 1, p - 1));
    if (pos(',', t) > 0) and (t[1] in ['0'..'9']) then t[pos(',', t)] := '.';
    if JestEmisja(t) then
      emisja := EmisjaZRadia(t)
    else if (t[1] in ['0'..'9']) and (pos('.', t) > 0) then begin
      if Pasmo(t) = '' then begin writeln('Poza pasmami amatorskimi: ', t); exit end;
      mhz := t
    end else if JestRST(t) and (rsto = '') then begin
      if rstn = '' then rstn := t else rsto := t
    end else begin
      uwagi := reszta;
      p := 255
    end;
    reszta := DbBezSpacji(copy(reszta, p + 1, 255))
  end;
  if ile > 0 then begin
    writeln('Juz bylo ', ile, ' QSO z ', znak, ', ostatnie:');
    DbIdz(db, ostatni);
    PokazQSO;
    imie := DbCzytaj(db, 'IMIE');
    qth := DbCzytaj(db, 'QTH');
    lok := DbCzytaj(db, 'LOKATOR')
  end;
  if not szybko or (Pasmo(mhz) = '') then
    repeat
      mhz := Pytaj('Czestotliwosc MHz', mhz);
      if Pasmo(mhz) = '' then writeln('Poza pasmami amatorskimi')
    until Pasmo(mhz) <> '';
  if not szybko then emisja := Wielkie(Pytaj('Emisja (SSB, CW, FM, FT8...)', emisja));
  if (emisja = 'CW') or (emisja = 'RTTY') then rst := '599' else rst := '59';
  if rstn = '' then rstn := rst;
  if rsto = '' then rsto := rst;
  if not szybko then begin
    rstn := Pytaj('RST nadany', rstn);
    rsto := Pytaj('RST odebrany', rsto);
    imie := Pytaj('Imie', imie);
    qth := Pytaj('QTH', qth);
    lok := Wielkie(Pytaj('Lokator', lok));
    uwagi := Pytaj('Uwagi', '')
  end;
  DbDopisz(db);
  DbUstaw(db, 'DATA', data);
  DbUstaw(db, 'CZAS', czas);
  DbUstaw(db, 'ZNAK', znak);
  DbUstaw(db, 'PASMO', Pasmo(mhz));
  DbUstaw(db, 'MHZ', mhz);
  DbUstaw(db, 'EMISJA', emisja);
  DbUstaw(db, 'RST_N', rstn);
  DbUstaw(db, 'RST_O', rsto);
  DbUstaw(db, 'IMIE', imie);
  DbUstaw(db, 'QTH', qth);
  DbUstaw(db, 'LOKATOR', lok);
  DbUstaw(db, 'UWAGI', uwagi);
  DbZapisz(db);
  if db.nr <= MaxHasz then skroty[db.nr] := h;
  write('Zapisano QSO nr ', db.nr, ': ', znak, ' ', Pasmo(mhz), ' ', mhz, ' ', emisja, ' ', rstn, '/', rsto);
  if uwagi <> '' then write(' ', uwagi);
  writeln
end;

{ ostatnie lacznosci (albo od numeru) }
procedure Lista(arg: string);
var od, i: integer;
begin
  od := Liczba(arg);
  if od < 1 then od := db.liczba - 14;
  if od < 1 then od := 1;
  Naglowek;
  for i := od to db.liczba do begin
    DbIdz(db, i);
    if not DbUsuniety(db) then PokazQSO
  end
end;

procedure Szukaj(wzor: string);
var i, ile: integer;
begin
  wzor := Wielkie(wzor);
  if wzor = '' then wzor := Wielkie(Pytaj('Znak (albo jego czesc)', ''));
  if wzor = '' then exit;
  ile := 0;
  for i := 1 to db.liczba do begin
    DbIdz(db, i);
    if not DbUsuniety(db) and (pos(wzor, DbCzytaj(db, 'ZNAK')) > 0) then begin
      if ile = 0 then Naglowek;
      PokazQSO;
      inc(ile)
    end
  end;
  writeln('Znaleziono: ', ile)
end;

procedure Usun(arg: string);
var n: integer;
begin
  n := Liczba(arg);
  if n < 1 then n := Liczba(Pytaj('Numer QSO do usuniecia', ''));
  if (n < 1) or (n > db.liczba) then begin writeln('Nie ma QSO nr ', n); exit end;
  DbIdz(db, n);
  Naglowek;
  PokazQSO;
  if DbUsuniety(db) then begin writeln('Juz usuniete'); exit end;
  if Wielkie(Pytaj('Usunac (T/N)', 'N')) = 'T' then begin
    DbUsun(db, true);
    DbZapisz(db);
    if n <= MaxHasz then skroty[n] := 0;
    writeln('Usuniete (rekord zostaje w pliku z gwiazdka, PACK w BAZA go usunie)')
  end
end;

procedure AdifPole(var t: text; nazwa, wart: string);
begin
  if wart <> '' then write(t, '<', nazwa, ':', length(wart), '>', wart, ' ')
end;

procedure Eksport;
var t: text; i, ile: integer; e: string;
begin
  assign(t, PlikAdif);
  rewrite(t);
  writeln(t, 'Dziennik ', mojZnak, ' - program LOG dla Maszyny 6809');
  writeln(t, '<ADIF_VER:5>3.1.4 <PROGRAMID:3>LOG <EOH>');
  ile := 0;
  for i := 1 to db.liczba do begin
    DbIdz(db, i);
    if not DbUsuniety(db) then begin
      AdifPole(t, 'CALL', DbCzytaj(db, 'ZNAK'));
      AdifPole(t, 'QSO_DATE', DbCzytaj(db, 'DATA'));
      AdifPole(t, 'TIME_ON', DbCzytaj(db, 'CZAS'));
      AdifPole(t, 'BAND', DbCzytaj(db, 'PASMO'));
      AdifPole(t, 'FREQ', DbCzytaj(db, 'MHZ'));
      e := DbCzytaj(db, 'EMISJA');
      if (e = 'USB') or (e = 'LSB') then begin
        AdifPole(t, 'MODE', 'SSB');
        AdifPole(t, 'SUBMODE', e)
      end else if e = 'CWR' then
        AdifPole(t, 'MODE', 'CW')
      else
        AdifPole(t, 'MODE', e);
      AdifPole(t, 'RST_SENT', DbCzytaj(db, 'RST_N'));
      AdifPole(t, 'RST_RCVD', DbCzytaj(db, 'RST_O'));
      AdifPole(t, 'NAME', DbCzytaj(db, 'IMIE'));
      AdifPole(t, 'QTH', DbCzytaj(db, 'QTH'));
      AdifPole(t, 'GRIDSQUARE', DbCzytaj(db, 'LOKATOR'));
      AdifPole(t, 'COMMENT', DbCzytaj(db, 'UWAGI'));
      AdifPole(t, 'STATION_CALLSIGN', mojZnak);
      AdifPole(t, 'MY_GRIDSQUARE', mojLokator);
      writeln(t, '<EOR>');
      inc(ile)
    end
  end;
  close(t);
  writeln('Zapisano ', ile, ' QSO do ', PlikAdif)
end;

procedure Statystyka;
var
  ile: array[1..IlePasm] of integer;
  i, j, razem: integer;
  p: string[5];
begin
  for j := 1 to IlePasm do ile[j] := 0;
  razem := 0;
  for i := 1 to db.liczba do begin
    DbIdz(db, i);
    if not DbUsuniety(db) then begin
      inc(razem);
      p := DbCzytaj(db, 'PASMO');
      for j := 1 to IlePasm do
        if Pasma[j] = p then inc(ile[j])
    end
  end;
  writeln('Lacznosci: ', razem);
  for j := 1 to IlePasm do
    if ile[j] > 0 then writeln(Pasma[j]:6, ile[j]:6)
end;

{ R - stan radia, R 7.074 - przestrojenie, R CW - zmiana emisji }
procedure Radio(arg: string);
var s: integer;
begin
  if catPredk = '0' then begin writeln('CAT wylaczony (C - konfiguracja)'); exit end;
  arg := Wielkie(arg);
  if arg <> '' then begin
    if arg[1] in ['0'..'9'] then begin
      if Pasmo(arg) = '' then writeln('Poza pasmami amatorskimi')
      else if not CatUstawMHz(arg) then writeln('Zla czestotliwosc')
    end else begin
      if arg = 'SSB' then
        if Liczba(copy(mhz, 1, pos('.', mhz + '.') - 1)) < 10 then arg := 'LSB' else arg := 'USB';
      if not CatUstawEmisje(arg) then writeln('Emisje radia: LSB USB CW CWR AM FM DIG PKT')
    end
  end;
  CzytajRadio;
  if not catOk then begin writeln('Radio nie odpowiada'); exit end;
  write(mhz, ' MHz ', Pasmo(mhz), ' ', emisja);
  s := CatSMetr;
  if s >= 0 then
    if s <= 9 then write('  S', s) else write('  S9+', (s - 9) * 10);
  writeln
end;

procedure Pomoc;
begin
  writeln('ZNAK      - nowe QSO z tym znakiem (np. SP5XYZ)');
  writeln('ZNAK dane - QSO w jednej linii, np. SP5XYZ CW 7.012 599 579 uwagi');
  writeln('N         - nowe QSO');
  writeln('L [nr]    - ostatnie lacznosci (albo od numeru)');
  writeln('S tekst   - szukaj znaku');
  writeln('U nr      - usun QSO');
  writeln('E         - eksport do ', PlikAdif, ' (ADIF)');
  writeln('W         - statystyka pasm');
  writeln('Z         - ustaw date i godzine UTC');
  writeln('R [MHz|emisja] - radio: stan, przestrojenie, emisja (CAT)');
  writeln('C         - twoj znak, lokator i predkosc CAT');
  writeln('K         - koniec')
end;

var
  linia, slowo, arg: string;
  p: integer;
begin
  writeln('LOG - dziennik lacznosci (? - pomoc)');
  Konfiguracja(false);
  OtworzLog;
  WczytajHasze;
  if not ZegarUstawiony then UstawZegar;
  mhz := '14.200'; emisja := 'SSB';
  writeln(mojZnak, ', w dzienniku ', db.liczba, ' QSO');
  CzytajRadio;
  if catOk then writeln('Radio: ', mhz, ' MHz ', emisja);
  koniec := false;
  repeat
    if catOk then CzytajRadio;
    write(mojZnak, ' ', copy(CzasTeraz, 1, 2), ':', copy(CzasTeraz, 3, 2), 'z');
    if catOk then write(' ', mhz, ' ', emisja);
    write('> ');
    readln(linia);
    linia := DbBezSpacji(linia);
    p := pos(' ', linia);
    if p > 0 then begin
      slowo := Wielkie(copy(linia, 1, p - 1));
      arg := DbBezSpacji(copy(linia, p + 1, 255))
    end else begin
      slowo := Wielkie(linia);
      arg := ''
    end;
    if length(slowo) >= 3 then
      NoweQSO(slowo, arg)
    else if slowo <> '' then
      case slowo[1] of
        'N': begin
               p := pos(' ', arg);
               if p = 0 then NoweQSO(arg, '')
               else NoweQSO(copy(arg, 1, p - 1), DbBezSpacji(copy(arg, p + 1, 255)))
             end;
        'L': Lista(arg);
        'S': Szukaj(arg);
        'U': Usun(arg);
        'E': Eksport;
        'W': Statystyka;
        'Z': UstawZegar;
        'C': Konfiguracja(true);
        'R': Radio(arg);
        'K', 'Q': koniec := true;
        '?', 'H', 'P': Pomoc;
      else
        writeln('Nieznane polecenie, ? - pomoc')
      end
  until koniec;
  DbZamknij(db)
end.
