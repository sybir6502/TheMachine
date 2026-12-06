{ Wieze Hanoi - rekurencja. }
program Hanoi;
var
  n, ruchy: integer;

procedure Przenies(ile: integer; skad, dokad, przez: char);
begin
  if ile > 0 then begin
    Przenies(ile - 1, skad, przez, dokad);
    inc(ruchy);
    writeln(ruchy:4, ': krazek ', ile, ' z ', skad, ' na ', dokad);
    Przenies(ile - 1, przez, dokad, skad)
  end
end;

begin
  write('Ile krazkow (1-10)? ');
  readln(n);
  if (n < 1) or (n > 10) then n := 3;
  ruchy := 0;
  Przenies(n, 'A', 'C', 'B');
  writeln('Gotowe, ruchow: ', ruchy)
end.
