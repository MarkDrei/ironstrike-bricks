# Vision

Ideensammlung, kein Bauplan. Vor größeren neuen Funktionen gegen den Stand prüfen (unten) und die
Tabelle danach anpassen. **[M]** = vom Nutzer so gewünscht (2026-12-28), **[V]** = Vorschlag von Claude,
noch nicht entschieden.

## Leitidee
- [M] Ein friedliches Spiel: Man kommt weit, ohne gegen Monster zu kämpfen.
- [M] Trotzdem gibt es Fortschritt, der über Craften hinausgeht.
- [M] Schönes Licht ist ein Kernmerkmal. Die höchste Grafikstufe wird nie für schwache Geräte verschlechtert.

- [M] Es gibt sanften Druck durch die Umgebung. Er kann hart werden und Biome ohne passende Ausrüstung fast
  unbewohnbar machen (zu kalt, zu heiß, ...).
- [M] Fliegen gibt es im eigentlichen Spiel nicht, nur zum Testen oder in einem Kreativmodus.

## Bewohner (Vorbild Terraria)
- [M] Wer passenden Wohnraum baut, bekommt neue Bewohner. Sie tauchen von selbst auf.
- [M] Sie tragen mehr bei als Händler.
- [M] Die ersten drei: Marla, Bolko und Nimm, siehe `story.md`. Jeder hat einen Zweck: Geschichte, Handel oder beides.
- [M] Figuren (2026-12-29): kindgerecht, positiv, detailliert. Gewählt ist der Stil „Trickfilm“: schlanke Figuren mit großem, ausdrucksvollem Kopf und bunter Kleidung. Auch der Fährmann ist so gebaut.
- [V] Jeder Bewohner bringt eine Fähigkeit statt eines Ladens, z. B. Steinmetz (neue Blockformen),
  Gärtnerin (Pflanzen wachsen, Setzlinge), Laternenmacher (neue Lichtquellen), Kartograf (zeigt Orte).
- [M] Wohnraum-Erkennung ist gebaut, für Bretter, Blöcke, Mischungen und Höhlen: geschlossen, Tür oder Durchgang (1 x 2 Blöcke, auf Bodenhöhe) nach draußen, 12 m², ein Bett je Bewohner, Licht.
- [V] Wohnraum-Regel: geschlossener Raum, Tür, Licht, Mindestgröße. Dazu je Bewohner ein Wunsch
  (Material, Aussicht, Höhe, Nähe zu Wasser).
- [M] Eine einzige Siedlung oder mehrere Heimaten: beides geht. Wer mehrere hat, muss gegebenenfalls reisen.
- [V] Zufriedene Bewohner bauen selbst sichtbar am Ort weiter oder helfen beim Abbau.

## Biome (Vorbild Valheim)
- [M] Man arbeitet sich von Biom zu Biom vor.
- [M] Der Grund für die Sperre ist nicht stärkere Gegner. Idee: etwas Bestimmtes erreichen, Biome aufwerten.
- [V] A) Biome sind verblasst: grau, neblig, still. Wer dort etwas wiederherstellt (Quelle, Leuchtfeuer,
  Garten), bringt Farbe, Licht und Tiere zurück, und die nächste Grenze öffnet sich.
- [V] B) Natürliche Hürden: Kälte, Dunkelheit, dichter Nebel, Schlucht. Die Lösung kommt von Bewohnern
  und Material des vorigen Bioms (Wärmelampe, Laterne, Brücke).
- [V] A und B ergänzen sich: B bringt einen hinein, A ist das Ziel dort.

- [M] Ein Biom füllt immer ein ganzes Karree, der Fluss ist die Grenze. Um den Start liegt immer Flachland mit vielen Bäumen und
  Büschen (Nutzer, 2026-12-30, gebaut).

## Wasser und Flüsse
- [M] Wasser gibt es vor allem als Flüsse. Sie fließen immer nach Süden, sind netzartig verteilt, verzweigen
  sich und kommen wieder zusammen. Jede Richtung kommt vor, außer direkt Ost-West.
- [M] Alle Flüsse liegen auf Höhe null.
- [M] Das Land zwischen den Flüssen (Karree) hat eine Mindest- und eine Höchstgröße, im Mittel
  etwa das Fünffache der ersten Testwelt (rund 1 km). Ein Karree kann auch ganz
  mit Wasser gefüllt sein, dann in allen Welten.
- [M] Reisen zu Wasser ist besonders attraktiv. Schiffe bauen ist ein zentrales Element, auch für Fracht.
- [M] Schiffe sind feste Typen, nicht frei aus Blöcken gebaut.
- [V] Umsetzung: verzerrtes Rautengitter, dessen Kanten nach Südwesten, Süden und Südosten laufen. Aus dem Seed
  an jeder Stelle einzeln berechenbar, also auch für eine endlose Welt.
- [V] Strömung: nach Süden geht es leicht, nach Norden braucht es Ruder, Segel oder später einen Antrieb.

## Parallele Welten (Vorbild "The Long World")
- [M] Es gibt parallele Welten. Beim Wechsel bleiben die XYZ-Koordinaten erhalten.
- [M] Wechseln geht nur auf dem Wasser, damit niemand in einer Wand oder über einem Abgrund landet. Das Wasser
  liegt in allen Welten eines Seeds an der gleichen Stelle.
- [M] Der Wechsel muss erst freigeschaltet werden. Gebaut am 2026-12-30 als Flusslaterne: ruhige Flamme (Fährmann, +1), klares Glas
  (Bolko, +2 und +3), Glutflamme (drei Glutblumen aus +2 oder +3, ab +4), blaues Licht (Nimm, alle Welten unten).
- [M] Mitnehmen kann man nur bestimmtes Material (anfangs z. B. nur Holz). Bewohner, Gegenstände oder Ähnliches
  lockern das mit der Zeit.
- [V] Nur natürliches Wasser zählt, eigene Kanäle nicht. Steht drüben etwas im Fluss (Brücke, Schiff), ist der
  Wechsel an dieser Stelle gesperrt.
- [M] In der Heimatwelt und in den Welten darüber sind die Biome mild; das Aschenland gefiel dem Nutzer nicht und ist weg
  (2026-12-30). Oben sollen neue Biome mit eigenen Tieren dazukommen, unten wird es immer kälter.
- [M] Fünf neue Biome für oben, gebaut (Nutzer, 2026-12-30: "gefallen mir alle"): Kirschhain ab +2 (roter Panda, Pfau), Lavendelhügel ab +3
  (Schaf, Schmetterlinge), Riesenwald ab +4 (Bär, Eule), Kristallland ab +5 (Steinbock, Leuchtkäfer), Blaue Lagune ab +6
  (Schildkröte, Flamingo).
- [M] Später, noch nicht bauen: ein Feenland mit Schlössern, Feen und Einhörnern.
- [M] Je höher die Welt, desto wertvoller die Rohstoffe (Nutzer, 2026-12-30): Diamanten und Erze für besseres Werkzeug gibt es
  erst weiter oben oder dort in größerer Menge. Gebaut: Kohle und Kupfer ab der Heimat, Eisen ab +2, Silber und einzelne Diamanten ab
  +4, Sternerz ab +6; jedes Erz wird von Welt zu Welt mehr und ist in der Tiefe etwas häufiger. Dazu fünf Stufen Werkzeug.
- [M] Welt +7 ist vorerst das obere Ende, später geht es weiter (Nutzer, 2026-12-30).

## Überleben (Nutzer, 2026-12-28)
- [M] Hunger. Im Startbiom ist er leicht zu stillen: viele Beerensträucher, die nachwachsen (über Nacht oder nach Zeit).
- [M] Biome haben Parameter, wie viel wovon wächst (Waldichte, Beerensträucher, ...).
- [M] Unbehagen: steigt nachts draußen, bei Kälte und ohne genug Licht. Seit 2027-01-01 mit Wirkung in Stufen (Herzklopfen und
  Flüstern, langsamere Ausdauer, Schatten, die nicht da sind), nie mit Schaden. Oben beruhigt Licht, unten steigt es immer, je tiefer, desto schneller. Grund für einen Unterschlupf, auch ohne Monster. Später helfen Lampen,
  warme Kleidung und Ähnliches.
- [M] Bett: überspringt die Nacht. Fackel: erste baubare Lichtquelle.

## Führung und Geschichte (Nutzer, 2026-12-28)
- [M] Flaschenpost: Briefe von jemandem, der schon einmal hier war. Er hat Charakter, erzählt von sich und seinen
  Erlebnissen und gibt klare Tipps, z. B. woraus er eine Werkbank gebaut hat. Keine Rätsel.
- [M] In Flaschenposten stecken auch Rezepte; vielleicht kommt schon die Werkbank mit der ersten.
- [M] Der Fährmann: leuchtende Gestalt im Boot auf dem Fluss.
- [M] Quests lassen sich auswählen, ein Marker zeigt dann die Richtung.

- [M] Wen der Schreiber sucht, bleibt offen; es braucht eine starke Pointe. Ganz am Ende kann man ihn vielleicht finden:
  Er wohnt am Ende der Welt, hat sich zur Ruhe gesetzt und sein Ziel erreicht. Noch nicht einbauen.
- [M] Ton oben: ein bisschen lustig und leichtmütig. "Jonte" gefällt nicht. [E] **Fiete Kiesel**. Verworfen: Ole Pfriem, Tjark Bohle,
  Knut Kiesel, Balduin Spant.
- [M] In den dunklen Welten läuft eine Parallelgeschichte mit ganz anderem Ton und Verlauf. Ob man Aufgaben eher auf
  der Plus- oder der Minusseite erfüllt, wirkt sich auf die jeweils andere Welt aus.
- [V] Wirkung: Waage des Flusses (heller / dunkler), geliehenes Licht (Leuchtfeuer unten kostet oben Farbe),
  Bewohner träumen von unten, Aufgaben brauchen Dinge der anderen Seite. Keine Seite ist "falsch".

## Klang (Nutzer, 2026-12-28)
- [M] Effekte für alles, was passiert; ruhige Hintergrundmusik; Geräusche je nach Biom (Fluss, Vögel, ...).

## Zwei Richtungen (Nutzer, 2026-12-28)
- [M] Welten nach oben (+1, +2, ...) sind immer friedlich und tragen das Hauptspiel.
- [M] Welten nach unten (-1, -2, ...) sind ein zweites Spiel mit Gegnern, Kampf und Leben, nicht unbedingt kinderfrei.
  Die erste ist noch sehr einfach. Der Zugang wird später gestaltet; bis dahin direkt über die Konsole.
- [M] Wer stirbt, wacht am ersten Startpunkt in Welt 0 auf ("böser Traum") und behält vorerst alles.

- [M] Himmelsbaum (Nutzer, 2026-12-30, gebaut): macht unten ein Gebiet friedlich: grünes Land, heller Himmel, keine
  Gegner, und nur dort ziehen Bewohner ein. Mehrere Bäume nah beieinander reichen weiter (ein kleiner Wald). Er steht sofort
  da. Gebaut wird er aus Beute der Gegner von Welt -1 und einer Glutblume; Nimm gibt den Auftrag und zieht danach hinunter.
- [M] Später: gespiegelte Aufgabenreihen, unten düster, oben heiter. 
- [M] Drei Siegel (Nutzer, 2026-12-30, gebaut): Festung, Grabmal und Tempel in anderen Biomen von Welt -1 öffnen ein Tor, dahinter
  liegt das Licht für Welt -2. Jede tiefere Welt bekommt ihre eigene Aufgabe, dort findet man nach und nach Nimms Geschwister.
- [M] Nachtstein (Nutzer, 2026-12-30): lässt sich erst mit etwas aus einer noch tieferen Welt abbauen (Sternhammer aus Welt -3, gebaut).

## Kommende Spielmechaniken (Nutzer, 2026-12-31: festgehalten, wird später verfeinert, noch nichts davon bauen)
### Boote und Entfernungen
- [M] Mit der Zeit kommen größere und schnellere Boote. Boote spielen eine zentrale Rolle.
- [M] Das ergibt nur mit echten Entfernungen Sinn.
- [V] Darum weite Wege zu Aufgaben nicht kürzen. Gemessen (10.929 Seeds): Bauten unten typisch 350 bis 700 m vom Start, 1 von 10 weiter
  als 800 bis 1.400 m, höchstens 4,1 km. Ein Land ist im Mittel 960 m breit, das Ruderboot fährt 10 m/s.

### Mitnehmen zwischen den Welten
- [M] Nicht jeder Gegenstand darf mit. Was mitdarf, wird erst mit der Zeit freigeschaltet; alles andere erarbeitet man in jeder Welt neu.
  So ist jede Welt eine Art Neustart: langsamer und komplexer.
- [M] Jede Welt hat ein eigenes Inventar; nur die Truhe im Boot nimmt etwas mit, anfangs alles, was gewachsen ist (Nutzer, 2027-01-01, gebaut).
- [M] Bolkos Quarz wird durch eine Silberbuche ersetzt, die nur in Welt +1 wächst (Nutzer, 2027-01-01, gebaut).
- [M] Knut Ballast (Name vom Nutzer gewählt), oben ein Schmuggler im Ruhestand in seinem umgedrehten Schiff, unten ein Pirat auf seinem überladenen
  Schiff, der nichts hergeben kann. Er verkleidet die Truhe (nur sie, nicht das Boot: Nutzer, 2027-01-01) mit besonderem Material, dann trägt sie mehr.
  Vom Nutzer bestätigt (2027-01-01), oben: Kirschholz aus +2 (Stein), Quarzglas aus +1 (Kohle, Kupfer, Eisen), Eisen mit Kristallen aus +5 (Silber, Diamant, Sternerz).
  Unten: Wurzelgeflecht aus -1 (Beute), Steinherzen aus -2 (Werkzeug und Waffen). Gebaut; seitdem gelten für die Truhe keine Ausnahmen mehr.
- Zu beachten, damit keine Aufgabe zur Sackgasse wird: Einige brauchen schon jetzt Dinge aus anderen Welten (Glutblumen aus +2 / +3 für
  Fährmann und Himmelsbaum, Silberholz aus +1 für Bolko, Sternerz für Fenn, Steinherzen für Lumm, Sternhammer aus -3 für die Kammern in -1).

### Nahrung
- [M] Nahrung zu beschaffen wird ein zentraler Bestandteil. Die vielen Beeren gibt es nur am Anfang, in anderen Welten so nicht mehr.
- [M] Anbauen wird ein Thema, vielleicht auch die Jagd (beides gebaut).
- [M] Hunger kommt schneller und wirkt spürbar, mit Symbolen für Schwächungen (später auch für Kämpfe). Oben bleibt alles vegetarisch, Tiere kann man dort
  nicht töten. Essbares wächst nur oben und im befriedeten Land unten (Nutzer, 2027-01-01). Erste Stufe: Apfelbäume (selten).
- [M] Getreide und Karotten gibt es nicht von Anfang an, sie kommen mit einer eigenen Questreihe (Nutzer, 2027-01-01). Aussäen, Wachsen, Brot aus Bolkos Ofen und die obere Questreihe von Korbin sind fertig.
  Beides wächst nur auf Acker, den man mit einer Harke aus Gras oder Erde macht und genauso wieder zurück (gebaut).
- [M] Unten wird gejagt: eine kleine Auswahl von Tieren, daraus wird Nahrung; der untere Korbin erlaubt und zeigt es (Nutzer, 2027-01-01, `docs/story.md`).
  Gebaut: dürrer Hase in -1, Hirsch in -2, Moorschwein ab -3, alle selten; Grill, Braten, Dörrfleisch und die Stärkung. [V] Möglich wären oben noch Fischen, Milch, Eier und Wolle; zahme Tiere werden nie gejagt.

### Magier (neuer Bewohner in zwei Fassungen)
- [M] Oben ein guter Magier mit hilfreichen Zaubern, z. B. Pflanzen schneller wachsen lassen (passt zum Anbauen).
- [M] Unten eine dunkle Fassung, die auch Kampfzauber lehrt.
- [M] Beide sind quasi dieselbe Person, einmal gut, einmal schlecht: Spiegelbilder (Nutzer, 2026-12-31).
- [M] Er bietet eine Questreihe an, oben und unten gespiegelt, ähnlich wie bei Marla.
- Zauber in der linken, rechten oder in beiden Händen (Wunsch 2027-01-01). Entwurf mit Feuer, Frost und Blitz über der offenen Hand liegt bereit.
- Offen: Was kostet ein Zauber? Wie zaubert man auf dem Handy?

### Spiegelbilder und Stimmen
- [M] Jede Figur hat unten ein eigenes Spiegelbild, außer Nimm, den Geschwistern, Fiete und Trude (Nutzer, 2026-12-31). Nimm und die Geschwister gibt es nur einmal,
  sie kommen von unten.
- [E] Die Spiegelbilder und ihre Gegenstücke wissen nichts voneinander: Es ist einfach eine parallele Wirklichkeit. Kein Text, in dem
  eine Figur von der anderen spricht, und keine Aufgabe zwischen beiden (Nutzer, 2026-12-31).
- [M] Jedes Spiegelbild bekommt eine eigene Stimme, also nicht die der Figur von oben.
- Stand: Marla (`Who::Mirror`), Bolko (`Who::Iron`) und der Fährmann (eigene Worte, `story::DEEP_TALKS`, vom Nutzer am 2026-12-31 abgenommen) haben
  eins. Der Magier kommt gleich in zwei Fassungen.
- [E] Bolko bekommt ein Spiegelbild, Fiete und Trude nicht (Nutzer, 2026-12-31). Offen: der Erzähler.
- [E] Bolko unten: sein einziges fertiges Projekt ist er selbst. Arm und Bein aus Metall, Linse als Auge, Zahnräder in der Brust,
  Aufziehschlüssel im Rücken; schaut wach, nicht traurig (Nutzer, 2026-12-31). Er steht still in Welt -1, bis man ihm den Schlüssel aus seiner
  verlassenen Werkstatt bringt, zieht dann unter einem Himmelsbaum ein und tauscht Werkzeuge gegen Beute (`iron.rs`).
- [E] Der untere Bolko erklärt nach seinem Wunsch das Eisenwerk, eine düstere dritte Farbe für alle Bauteile: dunkle genietete Platten, Rost,
  Zahnräder, Rohre. Fenster bleiben normal, nichts leuchtet (Nutzer, 2026-12-31).
- [M] Für später: ein zweiter düsterer Stil „Moor und Knochen“ (Moos, Wurzeln, Rippen auf dem First, Schädel; ohne leuchtende Fenster). Dem
  Nutzer gefällt er sehr. Wer ihn bringt, ist offen.

### Marla unten
- [M] In den Welten unter der Heimat sieht Marla dunkel aus (Nutzer, 2026-12-31, aus Bildern gewählt): vom Meer gezeichnet, zerrissener
  grüner Ölmantel, Tang, Seepocken, traurige, normale Augen, nur ein Bein, zwei Krücken. Modell: `marla_dark.bin`.
- [M] Sie ist ein Spiegelbild (Nutzer, 2026-12-31): eine zweite Marla, die unten lebt und für die der Schiffbruch schlimmer ausging. Die
  fröhliche Marla bleibt oben wohnen. So auch beim Fährmann und beim Magier.

### Zwerge
- [M] Eine riesige Zwergenfestung mit großen unterirdischen Hallen und Labyrinthen.
- [M] Zwerge sind zentral, um neue Spitzhacken, seltene Erze und Ähnliches zu bekommen.
- Offen: In welcher Welt, oben oder unten? Was wird aus den jetzigen Werkzeugrezepten, für die nur Erz und Werkbank nötig sind?
  Die Festung wäre viel größer als alle bisherigen Bauten: vorher die Bildrate auf dem Handy bedenken.

### Teleporter
- [M] Immer zwei sind miteinander verbunden, auch über Welten hinweg, auch zwischen oben und unten. So baut man sich Abkürzungen.
- [M] Sie sind teuer oder brauchen seltene Rohstoffe, und zwar in der Oberwelt andere als in der Unterwelt.
- Offen: Wie finden zwei zueinander? Entweder die beiden zuletzt gebauten, oder der Spieler wählt eine Kennung (Farbe oder Zahl).
  [V] Kennung aus Farbe: am Teleporter antippen, man sieht sie von weitem, und nichts verstellt sich, wenn man einen dritten baut. Ist eine Farbe
  schon zweimal vergeben, ist sie nicht mehr wählbar. Wird einer abgebaut, wartet der andere dunkel auf einen neuen Partner.
- Offen: Was darf hindurch? [V] Es gelten dieselben Mitnahme-Regeln wie im Boot, sonst umgeht man sie. Man kommt nur in Welten, die die
  Flusslaterne schon geöffnet hat. Damit Boote wichtig bleiben: der Weg dorthin ist beim ersten Mal immer das Boot, schwere Fracht
  geht nur im Schiff.

### Zusammenhang [V]
- Entfernung macht Boote wichtig, Mitnahme-Regeln machen Fracht und jede neue Welt wichtig, Anbauen gibt dort einen Grund zu bleiben, Magier
  und Zwerge helfen dabei. Zuerst wohl die Mitnahme-Regeln, weil alles andere davon abhängt.

## Offene Fragen
1. Was macht man in den ersten 30 Minuten?
2. Wie viele Welten: wenige von Hand geprägte oder beliebig viele erzeugte?

## Folgen für die Technik
- Flüsse hängen nur vom Seed ab, das Land von Seed und Weltnummer.
- Ein Spielstand merkt sich Änderungen je Welt und Chunk. Im RAM liegt nur die aktuelle Welt.
- [M] Alte Spielstände dürfen vorerst verloren gehen, der Generator darf sich also noch ändern.

## Stand gegen Vision (2026-12-28)
| Baustein | Stand | Es fehlt |
|---|---|---|
| Abbauen und Bauen | Inventar, Werkbank, Werkzeuge aus Holz und Stein; Häuser aus Bretter-Teilen (Boden, Wand, Fenster, Tür, Geländer, Treppe, Dach), mehrere Stockwerke, ganzes Haus aufziehen; runde Türme, Zinnen, Schlossfarben; Ausstellungswelt `/bauten` | Glas, weitere Teile und Materialien |
| Talente | steigen durch Benutzen: Spitzhacke, Schaufel, Axt, Laufen, Schwimmen, Rudern | weitere, Belohnungen |
| Licht | Tag/Nacht, Fackeln, Lagerfeuer als Deko | Lampen |
| Überleben | Hunger mit Wirkung und Symbolen, Beeren, Äpfel, Setzlinge, Unbehagen mit Wirkung in Stufen, Bett | warme Kleidung, Questreihe für Getreide und Karotten, weitere Gerichte |
| Speichern | automatisch, je Seed ein Spielstand | Neue Welt im Menü (bisher Befehl `/new`) |
| Biome | Steppe, Wald, Berge, Schneeland, Sandmeer; weit unten Eisfeld; oben Kirschhain, Lavendelhügel, Riesenwald, Kristallland, Blaue Lagune | Hürden, später Feenland |
| Tiere | zwanzig freundliche Arten, dazu Schmetterlinge und Leuchtkäfer, je nach Biom, grasen, streifen umher, scheue laufen weg, haben Stimmen, werden durch Beeren zahm und begleiten einen | zahme Tiere speichern, Nutzen |
| Bewohner | Einzug von Marla, Bolko und Nimm, je ein Wunsch, Gespräche, Tausch, Geschenke; Bolko schenkt den Bauhammer; Marlas Schiff: Wandtafel und acht Fundstücke bis Welt +7, dunkle Reihe mit vier Funden bis Welt -4 | weitere Nebenquests, Ende von Marlas dunkler Reihe in Welt -5, Tagesablauf |
| Welt | endlos | |
| Wasser und Flüsse | Flussnetz, Seen, Schwimmen, Strömung fürs Boot | |
| Schiffe | ein Ruderboot, an der Werkbank baubar, Strömung | weitere Typen, Fracht |
| Parallele Welten | Wechsel im Boot, beliebig viele Welten, Freischalten über die Flusslaterne in mehreren Stufen, oben zuletzt mit Marlas Linse; Inventar je Welt, Truhe im Boot, fünf Verkleidungen von Knut Ballast | |
| Klang | Effekte, Fluss, Wind, Vögel, Grillen, Feuer, ruhige Musik, Stimmen für Briefe, Fährmann, Erzähler und Bewohner | |
| Welten unten | Dämmerwald, Moor, fünf Gegner je nach Gebiet, ab Welt -3 stärkere Leuchtversionen, eigene Angriffe je Gegner (auch aus der Ferne), Schwerter mit drei Hieben, Parade, Schilde, Hände in Handschuhen, Ausweichschritt, Ausdauer, Leben, böser Traum, Himmelsbaum mit friedlichem Land, drei alte Bauten mit Siegeln und Wachen, Tor zu Welt -2, Bergwerk mit Lumm, gemalte Höhle mit Fenn, Sternhammer und Kammern, singendes Eis mit Ilk | Himmelsfresser, gespiegelte Aufgaben |
| Geschichte | sechs Briefe als Flaschenpost, vorgelesen, mit Rezepten, Logbuch mit wählbaren Aufgaben, altes Haus; Neben-Aufgaben vorbereitet; Erzähler an acht Stellen; neue Hauptaufgaben gleich aktiv; Fährmann in der Dämmerung, seine Forderung (drei Glutblumen), Brief 7 und 8, Fietes Lager in Welt +4 | Kapitel davor, Finale: Flaschenpost, Brief von beiden, Rückkehr von Fiete und Trude (`story.md`), weitere Bewohner |
| Druck durch Klima | nichts | Temperatur, Ausrüstung |
| Fliegen | nur mit `/fly`, zum Testen | Kreativmodus |
