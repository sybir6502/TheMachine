{ Zgadywanka: komputer losuje liczbe od 1 do 100, a gracz zgaduje. }
program Zgadnij;
var
  liczba, proba, ruchy: integer;
  odp: char;
begin
  randomize;
  writeln('ZGADYWANKA - zgadnij liczbe od 1 do 100');
  repeat
    liczba := random(100) + 1;
    ruchy := 0;
    repeat
      write('Twoja proba: ');
      readln(proba);
      inc(ruchy);
      if proba < liczba then writeln('Za malo!')
      else if proba > liczba then writeln('Za duzo!')
    until proba = liczba;
    writeln('Brawo! Zgadles w ', ruchy, ' ruchach.');
    write('Jeszcze raz (T/N)? ');
    readln(odp)
  until upcase(odp) <> 'T'
end.
