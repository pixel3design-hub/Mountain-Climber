# Manuale di Mountain Climber

<img src="../icon.png" width="72" alt="icona di Mountain Climber">

App per il **Mountain DisplayPad**: dodici tasti, ognuno con il suo schermo da
102×102 pixel. Mountain ha chiuso e Base Camp esisteva solo per Windows; questa
app pilota il pad direttamente via USB, su Linux.

Indice

1. [Cosa serve](#1-cosa-serve)
2. [Installazione](#2-installazione)
3. [Primo avvio](#3-primo-avvio)
4. [La finestra](#4-la-finestra)
5. [Assegnare un'azione a un tasto](#5-assegnare-unazione-a-un-tasto)
6. [Icone](#6-icone)
7. [Profili e cambio scena automatico](#7-profili-e-cambio-scena-automatico)
8. [Suoni e uscite audio](#8-suoni-e-uscite-audio)
9. [Il file di configurazione](#9-il-file-di-configurazione)
10. [Riga di comando](#10-riga-di-comando)
11. [Quando qualcosa non va](#11-quando-qualcosa-non-va)
12. [Limiti noti](#12-limiti-noti)
13. [Dove sono i file](#13-dove-sono-i-file)

---

## 1. Cosa serve

| Requisito | Note |
|---|---|
| Mountain DisplayPad (USB `3282:0009`) | Il MacroPad non è supportato: qui servono i display |
| Linux con Wayland o X11 | Sviluppata e provata su KDE Plasma 6 con Wayland |
| Accesso al pad e a `/dev/uinput` | Li danno le regole udev installate col pacchetto |
| KDE Plasma (solo per il cambio scena automatico) | Altrove i profili si cambiano a mano |

Non serve Mountain Base Camp, non serve Windows, non serve wine.

## 2. Installazione

### Pacchetto

```sh
sudo apt install ./mountain-climber_0.1.0_amd64.deb     # Debian/Ubuntu
sudo dnf install ./mountain-climber-0.1.0-1.x86_64.rpm  # Fedora
yay -S mountain-climber                                 # Arch, quando pubblicato
```

Il pacchetto installa anche `/usr/lib/udev/rules.d/99-mountain-climber.rules` e
ricarica udev. **Stacca e riattacca il pad una volta**: i permessi sui nodi
hidraw vengono applicati all'enumerazione.

### Dai sorgenti

```sh
cargo build --release
sudo install -Dm755 target/release/mountain-climber /usr/local/bin/mountain-climber
sudo install -Dm644 resources/99-mountain-climber.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

### Cosa serve davvero

| Cosa | Perché |
|---|---|
| Lettura/scrittura sui nodi `hidraw` del pad | comandi ai display e lettura dei tasti |
| Endpoint USB dell'interfaccia 1 | è lì che passano i pixel dei display |
| `/dev/uinput` | la tastiera virtuale che digita le scorciatoie, su Wayland come su X11 |

Senza `/dev/uinput` il pad funziona lo stesso, ma ogni azione di tipo
"scorciatoia" o "testo" fallisce con un avviso in basso nella finestra.

## 3. Primo avvio

```sh
mountain-climber
```

La finestra si apre sulla scena **Desktop**, dodici tasti vuoti e numerati. Il
badge in alto dice `connesso` quando il pad risponde.

- **Chiudere la finestra non chiude l'app**: va nell'area di notifica, i tasti
  continuano a funzionare. Per uscire davvero: `Esci` dal menu dell'icona.
- `mountain-climber --minimized` parte già nell'area di notifica. È la modalità da
  usare per l'avvio automatico:

  ```sh
  # ~/.config/autostart/mountain-climber.desktop
  [Desktop Entry]
  Type=Application
  Name=Mountain Climber
  Exec=mountain-climber --minimized
  ```

- `mountain-climber --ui-preview` apre la finestra con contenuti finti e nessun
  dispositivo collegato: serve a guardare l'interfaccia, o a lavorarci, senza il
  pad sulla scrivania.

Un solo processo può usare il pad. Se ne avvii un secondo, il primo resta
padrone del dispositivo.

## 4. La finestra

![La finestra di Mountain Climber](img/finestra.png)

**Barra in alto**
- `connesso` / `non collegato`: stato del pad. In caso di errore il testo dice
  cosa è andato storto.
- menu delle **scene** e campo con il **nome** della scena attiva (modificabile).
- **Luce**: luminosità degli schermi su cinque livelli (0, 25, 50, 75, 100),
  gli stessi che accetta il firmware del pad.
- interruttore **auto per app**: acceso significa che la scena cambia da sola
  seguendo la finestra in primo piano.

**Colonna sinistra**
- **Profili**: l'elenco. Un clic seleziona la scena, `Nuovo`, `Duplica`,
  `Elimina`. La scena attiva ha il bordo blu.
- **Auto per app**: la finestra in primo piano, le regole, il menu `Scegli
  finestra…` per aggiungerne una, e la riga che dice se il riconoscimento è
  attivo.

**Griglia dei tasti**
Dodici riquadri, due file da sei, nell'ordine del pad. Ogni riquadro mostra
l'icona, l'etichetta e il riepilogo dell'azione. Bordo blu = tasto selezionato,
bordo blu tenue = invio in corso.

**Editor, sotto la griglia**
A sinistra etichetta e azione, a destra la libreria icone. `Prova` esegue
l'azione adesso, `Invia al pad` ricarica solo quel tasto.

In basso la riga con il percorso del file di configurazione e gli eventuali
avvisi, che spariscono dopo qualche secondo.

## 5. Assegnare un'azione a un tasto

1. Clicca il tasto nella griglia.
2. In **Tipo** scegli il tipo di azione.
3. Compila i campi che compaiono nel riquadro sotto.
4. `Prova` per vedere subito l'effetto, `Invia al pad` per aggiornare lo schermo
   del tasto.

Le modifiche vengono salvate da sole: non c'è un pulsante Salva.

### Scorciatoia

![Editor di una scorciatoia](img/scorciatoia.png)

Una o più combinazioni separate da virgole: `ctrl+s`, `ctrl+shift+t, ctrl+enter`.

- **Ripetizioni**: quante volte ripetere l'intera sequenza, da 1 a 5.
- **Pausa dopo la sequenza**: attesa in millisecondi tra una ripetizione e
  l'altra (da 0 a 250).

Nomi riconosciuti (tutti in minuscolo):

| Gruppo | Nomi |
|---|---|
| Modificatori | `ctrl`, `alt`, `shift`, `meta` (o `super`, `win`) |
| Lettere e cifre | `a`…`z`, `0`…`9` |
| Funzione | `f1`…`f24` |
| Navigazione | `enter`, `tab`, `esc`, `space`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `up`, `down`, `left`, `right` |
| Multimedia | `playpause`, `nextsong`, `previoussong`, `stop`, `volumeup`, `volumedown`, `mute`, `micmute` |
| Punteggiatura | `minus`, `equal`, `comma`, `dot`, `slash`, `semicolon`, `apostrophe`, `grave`, `leftbrace`, `rightbrace`, `backslash` |
| Altro | `menu`, `capslock`, `print`, `brightnessup`, `brightnessdown` |

I tasti vengono digitati in una finestra qualsiasi, quindi la combinazione arriva
all'applicazione che ha il fuoco.

### Testo

Scrive il testo carattere per carattere. Il layout non è una scelta dell'app:
la tastiera virtuale manda i codici dei tasti, e la mappa fra codici e caratteri
è quella che il sistema ha già configurato (libxkbcommon, la stessa che usa il
compositor). Su una tastiera italiana `à`, `è` e `€` escono dai loro tasti; su
una americana escono le lettere americane. Non c'è niente da impostare.

Un carattere che il layout non ha (un'emoji, o una lettera di un alfabeto che la
tastiera non prevede) non viene inventato: l'azione si ferma e l'avviso dice
quale carattere non è digitabile.

### Comando o app

Due strade, nello stesso tipo di azione:

- **Applicazione installata**: l'elenco delle app trovate nei file `.desktop` del
  sistema. Sceglierne una compila il campo sotto con la sua riga di comando.
  `Aggiorna` rilegge l'elenco dopo un'installazione.
- **Comando**: qualunque cosa passi a `sh -c`. Esempi: `konsole`,
  `xdg-open https://example.com`, `~/bin/backup.sh`, `systemd-run --user ...`.

### Scena

Passa a un'altra scena, icone comprese. È così che si costruisce un tasto
"torna alla scena principale".

### Luminosità

Imposta la luminosità degli schermi del pad, sugli stessi cinque livelli dello
slider in alto. Utile di sera, quando 75% acceca.

## 6. Icone

![Il selettore di file del sistema](img/dialogo.png)

Tre modi per assegnare un'icona:

1. **Trascina** uno o più file sulla finestra: finiscono nella libreria e il
   primo viene assegnato al tasto selezionato.
2. **Sfoglia…** apre il selettore di file di KDE, con il filtro sulle immagini.
3. Clicca una miniatura della libreria.

Formati: PNG, JPG, GIF, WebP. Vengono ridimensionate a 102×102 mantenendo le
proporzioni e centrate su uno sfondo scuro, quindi un'icona rettangolare non si
deforma: resta con due bande ai lati.

### Cartelle per scena

`~/.config/mountain-climber/icons/` è la libreria condivisa, `icons/<scena>/` è la
libreria di una singola scena. Il menu `Tutte le scene` in alto a destra
dell'editor filtra la griglia e decide **dove finiscono** i file importati:

- con `Tutte le scene` i file vanno nella cartella condivisa;
- con una scena selezionata vanno in `icons/<scena>/`.

Creando o duplicando una scena, la sua cartella viene creata subito.

### Icone animate

Un GIF (o WebP animato) diventa un'icona animata: l'app invia i fotogrammi uno
dopo l'altro al pad, che non ha un timer proprio. Sotto la libreria compare
`▶ icona animata: N fotogrammi`, e l'anteprima nella griglia e nell'editor si
muove insieme al tasto.

- massimo 64 fotogrammi per icona;
- la durata di ogni fotogramma viene tenuta tra 20 e 1000 ms (un GIF con ritardo
  zero verrebbe riprodotto a una velocità che il pad non regge);
- un fotogramma costa circa 17 ms di trasferimento, quindi un'animazione a
  250 ms per fotogramma lascia il pad libero quasi tutto il tempo.

## 7. Profili e cambio scena automatico

Una **scena** (o profilo) è un insieme di dodici tasti con le loro icone. Ogni
scena ha un nome modificabile dal campo in alto.

### Regole per applicazione

Nella colonna sinistra, sotto `Auto per app`:

1. Scegli una scena dall'elenco dei profili.
2. Nel menu **Scegli finestra…** seleziona la finestra dell'app che vuoi
   associare: viene creata una regola `classe → scena attiva`. L'elenco è quello
   delle finestre aperte in questo momento, riportato da KWin, quindi puoi
   prendere anche un'app che non è in primo piano: l'unica finestra che non
   puoi "catturare per sbaglio" è quella di Mountain Climber, perché viene
   comunque mostrata per nome.
3. Ripeti per le altre app, assegnando ogni volta la scena che vuoi. Se l'app
   non è aperta in questo momento, scrivi la classe a mano nel campo della
   regola (`firefox`, `org.kde.kate`, `jetbrains-*`).

La classe è quella che KDE chiama `resourceClass`: `firefox`, `kitty`,
`org.kde.kate`, `jetbrains-idea`. Il confronto guarda il nome intero e anche
l'ultimo pezzo dopo il punto, quindi `kate` trova `org.kde.kate` e `konsole`
trova `org.kde.konsole`. L'asterisco vale come jolly: `jetbrains-*`, `*code*`.

Le regole si possono correggere a mano nei due campi di ogni riga, e si
cancellano con la ×.

### Accendere e spegnere

L'interruttore **auto per app**, in alto e nella colonna sinistra, è l'unico
comando: spento, la scena cambia solo quando la scegli tu. Acceso, quando cambi
finestra l'app guarda le regole e carica la scena corrispondente, icone comprese.
Se la finestra attiva non ha regole, la scena resta quella che c'era.

Su desktop diversi da KDE il riconoscimento non parte (la riga in basso a
sinistra lo dice) e i profili si cambiano a mano. Se `xdotool` è installato, su
X11 viene usato quello.

## 8. Suoni e uscite audio

![Editor di un'azione sonora](img/suono.png)

- **File audio**: `Sfoglia…` apre il selettore di file, oppure scrivi il percorso
  (`~/Musica/ping.oga`).
- **Uscita audio**: l'elenco dei dispositivi di uscita della sessione.
  `Uscita predefinita` segue la scelta di sistema; scegliendo un dispositivo, il
  suono parte solo lì. `Aggiorna` rilegge l'elenco se colleghi delle cuffie.
- **Volume**: da 0 a 100, applicato al singolo suono.

La riproduzione usa `pw-play`, poi `paplay`, poi `aplay`: serve solo che uno dei
tre sia installato, e su una sessione PipeWire o PulseAudio lo è.

## 9. Il file di configurazione

`~/.config/mountain-climber/config.toml`. L'app lo scrive da sola, ma si può
modificare a mano: viene riletto all'avvio. Se il file è rotto, viene copiato in
`config.toml.bak` e l'app riparte coi valori predefiniti, dicendolo con un
avviso.

```toml
[general]
active_profile = "desktop"   # scena attiva
brightness = 75              # 0-100
auto_profile = true          # cambio scena automatico

[[profile]]
id = "desktop"               # usato dalle regole e nei percorsi delle icone
name = "Desktop"             # nome mostrato

[[profile.key]]
index = 0                    # 0-11, l'ordine sul pad
label = "Term"
icon = "konsole.png"         # oppure "scena/icona.png", o un percorso assoluto
action = { type = "command", run = "konsole" }

[[profile.key]]
index = 1
label = "Salva"
action = { type = "keystroke", sequence = ["ctrl+s"], delay_ms = 30, repeat = 1 }

[[profile.key]]
index = 2
label = "Ping"
action = { type = "sound", file = "~/Music/ping.oga", volume = 65, sink = "57" }

[[profile.key]]
index = 3
label = "Gaming"
action = { type = "scene", profile = "gaming" }

[[app_rule]]
class = "kitty"
profile = "dev"
```

Campi delle azioni:

| `type` | Campi |
|---|---|
| `none` | nessun campo |
| `keystroke` | `sequence` (lista di combinazioni), `delay_ms`, `repeat` |
| `text` | `text` |
| `command` | `run` (passato a `sh -c`) |
| `sound` | `file`, `volume` (0-100), `sink` (id dell'uscita, opzionale) |
| `scene` | `profile` (id della scena) |
| `brightness` | `value` (0-100) |

A mano libera conviene scrivere le azioni come tabelle in linea
(`action = { type = "..." }`), come negli esempi: è la forma che il file usa
quando viene riscritto dall'app.

## 10. Riga di comando

```sh
mountain-climber                      # finestra
mountain-climber --minimized          # parte nell'area di notifica
mountain-climber --ui-preview         # interfaccia con dati finti, senza pad
mountain-climber --ctl show           # ricarica le icone della scena attiva
mountain-climber --ctl keys           # stampa i tasti premuti finché non annulli
mountain-climber --ctl brightness 40  # luminosità
mountain-climber --ctl apps           # applicazioni viste dal selettore
mountain-climber --ctl sinks          # uscite audio viste dal selettore
mountain-climber --ctl config         # profili e regole caricati, con avvisi
mountain-climber --ctl reset          # riavvia il pad via USB, senza cavo
mountain-climber --check-kwin         # prova il riconoscimento finestra e dice se fallisce
mountain-climber --version
```

`--ctl keys` e `--ctl show` hanno senso a finestra chiusa: il pad ha un solo
padrone.

Per vedere cosa succede davvero sul filo:

```sh
MOUNTAIN_CLIMBER_TRACE=1 mountain-climber
```

Stampa una riga per ogni immagine inviata, con il tempo di trasferimento: è il
modo per capire se un'animazione sta girando e a che ritmo.

## 11. Quando qualcosa non va

**Il pad dice "DisplayPad not plugged in" ma è collegato.**
L'interfaccia dei comandi è rimasta senza driver, e l'app non può parlarci. Non
serve staccare il cavo: appena si accorge che il pad è sul bus ma l'interfaccia
manca, esegue un **reset USB via software**. Il badge diventa `riavvio del pad…`,
il kernel ri-enumerata il dispositivo e le icone tornano da sole.

Se dopo tre tentativi non basta, il messaggio diventa esplicito e lì l'unica
strada resta il cavo. Puoi anche forzare un tentativo dal pulsante **Riavvia
pad** accanto al badge, che compare ogni volta che lo stato non è `connesso`.

Da terminale, con l'app chiusa:

```sh
mountain-climber --ctl reset
```

Con l'app aperta il comando si rifiuta di eseguire: un reset deciso da fuori
lascerebbe il pad acceso ma con gli schermi vuoti, perché l'app non si accorge
di essere stata scavalcata. Il pulsante, invece, passa dall'app e ricarica tutto.

Se il nodo non compare proprio, controlla che la regola udev sia installata:

```sh
ls /usr/lib/udev/rules.d/99-mountain-climber.rules
ls /sys/class/hidraw/
```

**Le icone spariscono dagli schermi.**
I display tengono le immagini in memoria, non su disco: ogni stacco, reset USB o
`udevadm trigger` li svuota. L'app se ne accorge e le rimanda da sola appena il
pad torna; se non succede, `mountain-climber --ctl show` forza il ricaricamento.

**Le scorciatoie non fanno niente.**
Quasi sempre è `/dev/uinput`:

```sh
ls -l /dev/uinput
```

Deve essere accessibile al tuo utente. Il pacchetto installa la regola; dopo aver
installato a mano serve `sudo udevadm control --reload-rules`. La finestra mostra
un avviso in basso quando la tastiera virtuale non è disponibile.

**Il cambio scena automatico non scatta.**
`mountain-climber --check-kwin`: se risponde `agente caricato` il collegamento con
KWin c'è, e allora il problema è la regola (classe sbagliata, oppure interruttore
spento). Se risponde con un errore, il desktop non è KDE o KWin non ha accettato
lo script: i profili restano manuali.

**Il cambio scena è partito e non torna.**
Una regola vale per la classe della finestra: se l'app che hai davanti non ha
regole, resta la scena caricata per ultima. Metti una regola per l'app da cui
vuoi tornare indietro, oppure cambia scena a mano.

**Il file di configurazione non si legge più.**
L'app lo copia in `config.toml.bak` e riparte coi valori predefiniti; l'avviso in
basso dice il numero di riga del problema. Il `.bak` è lì per recuperare le parti
buone.

**L'animazione va a scatti.**
Ogni fotogramma è un trasferimento completo di 31 KB. Con due o tre tasti animati
insieme il pad resta indietro: meglio un'animazione sola, o fotogrammi più lenti.

**Una tile mostra un testo tagliato.**
Il riepilogo dell'azione è una riga sola. Non è un errore: l'etichetta e il
riepilogo completi sono nell'editor.

## 12. Limiti noti

- Un solo processo può usare il pad: non c'è un demone separato, la finestra
  è l'app. Chiuderla la manda nell'area di notifica.
- Il riconoscimento della finestra è solo per KDE. Su GNOME e su wlroots non
  esiste un modo standard di chiedere al compositore qual è la finestra attiva,
  quindi resta il cambio manuale.
- Il testo usa il layout configurato nel sistema, con i limiti di quel
  layout: un carattere che non ha una combinazione diretta non viene digitato.
- Con il blocco maiuscole attivo il testo esce in maiuscolo: la tastiera
  virtuale non legge lo stato dei LED del sistema.
- Le icone animate si fermano a 64 fotogrammi e con ritardi tra 20 e 1000 ms.
- Le immagini sul pad non sopravvivono a un reset: nessuna scrittura in flash,
  il pad non ha memoria sua.
- Le app con `Terminal=true` vengono eseguite così come sono: se il comando ha
  bisogno di un terminale, va aperto esplicitamente (`konsole -e ...`).

## 13. Dove sono i file

| Percorso | Cosa |
|---|---|
| `~/.config/mountain-climber/config.toml` | configurazione, scene, regole |
| `~/.config/mountain-climber/config.toml.bak` | copia dell'ultimo file illeggibile |
| `~/.config/mountain-climber/icons/` | libreria icone condivisa |
| `~/.config/mountain-climber/icons/<scena>/` | icone di una scena |
| `/usr/lib/udev/rules.d/99-mountain-climber.rules` | permessi su pad e `/dev/uinput` |
| `/usr/share/mountain-climber/kwin-agent.js` | script che KWin carica per riportare la finestra attiva |
| `$XDG_RUNTIME_DIR/mountain-climber/` | copia dello script KWin in uso |

Per chi mette mano al codice: `docs/design.md` spiega dove stanno i colori, i
token di spaziatura e il confine tra interfaccia e logica; `README.md` ha la
tabella del protocollo USB, utile quando qualcosa va rimisurato.
