10 REM ZGADNIJ LICZBE - PRZYKLADOWY PROGRAM MASZYNA BASIC
20 CLS
30 PRINT "Pomyslalem liczbe od 1 do 100. Zgadnij!"
40 X=RND(100):P=0
50 INPUT "Twoj strzal";G
60 P=P+1
70 IF G<X THEN PRINT "Za malo":GOTO 50
80 IF G>X THEN PRINT "Za duzo":GOTO 50
90 PRINT "Brawo! Zgadles w ";P;" probach."
100 INPUT "Jeszcze raz (1=tak, 0=nie)";A
110 IF A=1 THEN 30
120 PRINT "Do zobaczenia!"
