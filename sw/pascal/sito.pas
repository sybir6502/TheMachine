{ Sito Eratostenesa: liczby pierwsze mniejsze od 2000. }
program Sito;
const
  N = 2000;
var
  zlozona: array[2..N] of boolean;
  i, j, ile: integer;
begin
  fillchar(zlozona, sizeof(zlozona), false);
  ile := 0;
  for i := 2 to N do
    if not zlozona[i] then begin
      write(i:5);
      inc(ile);
      if ile mod 10 = 0 then writeln;
      j := i * 2;
      while (j <= N) and (j > 0) do begin
        zlozona[j] := true;
        j := j + i
      end
    end;
  writeln;
  writeln('Liczb pierwszych: ', ile)
end.
