{ Notatnik: lista notatek na stercie (new/dispose), rekordy i napisy. }
program Notes;
type
  PNotatka = ^Notatka;
  Notatka = record
    nr: integer;
    tekst: string[60];
    nast: PNotatka
  end;
var
  lista: PNotatka;
  licznik: integer;
  polecenie: string;

procedure Dodaj(const t: string);
var p, q: PNotatka;
begin
  inc(licznik);
  new(p);
  p^.nr := licznik;
  p^.tekst := t;
  p^.nast := nil;
  if lista = nil then lista := p
  else begin
    q := lista;
    while q^.nast <> nil do q := q^.nast;
    q^.nast := p
  end
end;

procedure Pokaz;
var p: PNotatka;
begin
  if lista = nil then writeln('(brak notatek)');
  p := lista;
  while p <> nil do begin
    writeln(p^.nr:3, '. ', p^.tekst);
    p := p^.nast
  end
end;

procedure Usun(nr: integer);
var p, poprz: PNotatka;
begin
  p := lista; poprz := nil;
  while (p <> nil) and (p^.nr <> nr) do begin poprz := p; p := p^.nast end;
  if p = nil then writeln('Nie ma notatki ', nr)
  else begin
    if poprz = nil then lista := p^.nast else poprz^.nast := p^.nast;
    dispose(p)
  end
end;

function Szukaj(const wzor: string): integer;
var p: PNotatka; ile: integer;
begin
  ile := 0; p := lista;
  while p <> nil do begin
    if pos(wzor, p^.tekst) > 0 then begin
      writeln(p^.nr:3, '. ', p^.tekst);
      inc(ile)
    end;
    p := p^.nast
  end;
  Szukaj := ile
end;

var
  kod, n: integer;
  arg: string;
begin
  lista := nil; licznik := 0;
  writeln('NOTATNIK. Polecenia: D tekst, L, U nr, S wzor, K (koniec)');
  repeat
    write('> ');
    readln(polecenie);
    arg := copy(polecenie, 3, 255);
    if polecenie <> '' then
      case upcase(polecenie[1]) of
        'D': Dodaj(arg);
        'L': Pokaz;
        'U': begin val(arg, n, kod); if kod = 0 then Usun(n) else writeln('Zly numer') end;
        'S': begin n := Szukaj(arg); writeln('Znaleziono: ', n) end;
        'K': ;
      else writeln('Nieznane polecenie')
      end;
  until (polecenie <> '') and (upcase(polecenie[1]) = 'K');
  writeln('Wolna pamiec: ', memavail, ' bajtow')
end.
