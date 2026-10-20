# Piano delle prossime feature

Questo documento descrive le feature pianificate e come inserirle nell'architettura attuale. È una proposta da discutere: nulla è ancora implementato.

## Punto di partenza

| Crate | Ruolo oggi |
|---|---|
| `quickfiles` | Solo il binario (`main.rs`): crea `AppState`, la finestra e inizializza input e marker |
| `quickfiles_ui` | Tutto il resto: componenti GPUI, `AppState`, `TabData`, `History`, `Markers`, input vim-like, `load_dir` e `QuickItem` |
| `quickfiles_daemon` | Placeholder vuoto |

Osservazioni utili per le nuove feature:

- `QuickItem`, `ItemType` e `load_dir` (`features/files.rs`) non dipendono da GPUI, quindi sono candidati a spostarsi nel core (decisione rimandata).
- `TabData` deve restare serializzabile: lo stato nuovo di tab (selezione, filtro) sarà fatto solo di tipi semplici, senza handle GPUI.
- Il modulo `input` intercetta **tutti** i tasti e li interpreta come comandi. Per scrivere testo (filtro, regex) serve una modalità di input testuale, che oggi non esiste.
- `Sidebar` contiene solo `MarkersPanel`, con le righe disegnate a mano.
- I `Markers` vivono solo in memoria: non vengono salvati da nessuna parte.
- Non esiste una configurazione utente: l'unico file letto è il keymap (`keymap.json`, sovrapposto a quello di default incorporato), e la cartella iniziale (`home`) e gli hint dei marker sono fissati nel codice.
- `QuickItem` contiene solo `file_name` e `item_type`, e l'ordine (cartelle per prime, poi per nome) è fissato nell'`Ord` di `QuickItem` e applicato in `load_dir`. Non c'è modo di cambiarlo.
- Il layout ha due pannelli (`ParentFolder` e `CurrentFolder`) dentro `TabLayout`; il pannello della preview non esiste. `ParentFolder` e un'eventuale preview di cartella mostrano lo stesso tipo di contenuto.
- Non c'è logging: gli errori finiscono in `eprintln!` sparsi (per esempio nel caricamento del keymap) e in vari `unwrap`/`expect` che interrompono il programma.
- I colori sono costanti `Hsla` in `colors.rs`, usate in una ventina di punti dei componenti.

## Decisione strutturale: un crate core

Il crate `quickfiles` resta solo il binario dell'applicazione. Il codice condiviso va in `quickfiles_core` (libreria, senza GPUI), da cui possono dipendere `quickfiles_ui` e `quickfiles_daemon`. Il crate è già stato creato ed è vuoto, e fa parte del workspace.

**Cosa ci va ancora non è deciso.** Il criterio per ora è soltanto questo: nel core entra codice di basso livello sul filesystem in generale, utile sia alla UI sia al daemon. `QuickItem`, `load_dir` e, con il punto 8, i metadati e il criterio di ordinamento sono candidati, ma il loro spostamento si decide dopo. Il resto si valuta caso per caso, a mano a mano che serve.

Filtro e sostituzione con regex **non** vanno nel core: sono funzionalità della UI (punti 4 e 5).

## 1. Posizioni predefinite come marker

Le posizioni predefinite non sono un concetto separato dai marker: sono **marker di default** che l'utente potrà eliminare o modificare come gli altri.

**Marker su file di configurazione:** i marker vengono salvati in un file nella cartella di configurazione dell'utente (già disponibile con `directories::ProjectDirs`, come il keymap), in un formato leggibile e modificabile a mano (JSON, come il keymap). All'avvio `Markers` li carica, e a ogni `set`/`delete` li riscrive.

**Marker di default:** al primo avvio, cioè quando il file non esiste, viene generato con i marker costruiti da `directories::UserDirs` (home, Desktop, Documenti, Download, Musica, Immagini, Video), saltando le cartelle che non esistono. Da quel momento il file è dell'utente e non viene più sovrascritto, quindi un marker eliminato non ricompare.

**Lettere:** oggi un marker è identificato da una lettera. I marker di default ne ricevono una (per esempio `h` per la home, `d` per Download), così funzionano già con `'h`. Se le lettere non bastano o non convincono, il file può usare una chiave testuale; resta da decidere (vedi questioni aperte).

**UI:** nessuna sezione nuova: il `MarkersPanel` esistente mostra già tutti i marker.

**File separato dalla configurazione:** il file dei marker (`markers.json`) è scritto dall'applicazione a ogni modifica, mentre la configurazione del punto 6 è scritta solo dall'utente. Tenerli distinti evita che l'applicazione riscriva, e quindi rovini, un file con commenti o formattazione curata a mano.

## 2. Dischi e mount nella sidebar

**Dove:** la logica può stare in un modulo della UI o nel core (da decidere insieme al resto). `devices::list_devices() -> Vec<Device>` con `Device { name, mount_point, fs_type, total, available }`. Si usa il crate `sysinfo` (`Disks`), che copre Linux (root e altri mount) e Windows (unità `C:\`, `D:\`) senza codice per piattaforma. Si filtrano i filesystem virtuali (`tmpfs`, `proc`, `squashfs` degli snap, ecc.). Il supporto ai dischi non montati è escluso, come richiesto.

**UI:** le sezioni della sidebar diventano due, quindi conviene estrarre un componente `SidebarSection { titolo, righe }` condiviso da Markers e Devices. Sezione "Devices" con nome e mount point, aggiornata all'avvio e quando la sidebar viene mostrata. In futuro il daemon potrà notificare i mount/unmount (udev su Linux) al posto del polling.

Ordine finale della sidebar: Markers (con i marker di default) e Devices. I dischi restano una sezione a parte perché non sono marker: dipendono dallo stato del sistema e non vanno salvati.

## 3. Selezione dei file

**Stato:** `TabData` riceve `selection: BTreeSet<String>` (nomi di file nella cartella corrente), serializzabile come il resto del tab. Come `selected`, usa i nomi e non gli indici, quindi sopravvive a ricarica e filtro. Viene svuotata in `set_path` quando cambia cartella.

**Input:** `space` alterna la selezione dell'elemento corrente e scende di una riga (stile ranger); `v` inverte la selezione, `V` la azzera. Azioni nuove in `current_folder`, quindi nuove righe nel keymap JSON.

**UI:** `Item` mostra un indicatore per gli elementi selezionati e la status bar il conteggio. Taglia/incolla/elimina riceveranno l'insieme selezionato (o l'elemento corrente se è vuoto), ma questo è lavoro successivo: prima va deciso dove vivono il "clipboard" e le operazioni.

## 4. Filtro con `/`

**Modalità testuale:** in `input` si aggiunge una modalità "prompt". Quando il parser incontra `/` (nuova azione `current_folder::StartFilter`), `intercept_keystrokes` smette di interpretare i tasti come comandi e li inoltra a un buffer di testo (`Enter` conferma, `Esc` annulla, `Backspace` cancella). La status bar mostra `/testo`. La modalità è generica e servirà anche al punto 5.

**Stato:** `TabData.filter: Option<String>`, azzerato in `set_path` quando si naviga altrove, come richiesto. Il filtro si aggiorna a ogni tasto. È una funzionalità della UI.

**Applicazione:** `CurrentFolder` mantiene l'elenco completo e ne deriva quello visibile con una funzione del modulo `features` della UI (`filter::matches(name, pattern)`): regex case-insensitive se il pattern è tutto minuscolo (smartcase), con ripiego su sottostringa se la regex non è valida. La selezione del tab è per nome, quindi se l'elemento corrente sparisce si passa al primo visibile.

## 5. Sostituzione in blocco (bulk rename con regex)

**Nella UI:** ricerca regex, sostituzione con i gruppi di `regex` (`$1`, `${nome}`) e calcolo del piano sono funzionalità della UI. Un modulo `features/rename` produce una lista di `RenameOp { from, to }` solo per i nomi che hanno un match, e rileva i conflitti (due file con lo stesso nome finale, destinazione già esistente, nome vuoto).

**Il daemon riceve soltanto comandi di rinomina:** `Rename { from, to }` o una lista di coppie. Non conosce regex né filtri, e fa solo lavoro pratico e diretto. Il daemon si occupa di eseguire la lista in modo sicuro, con un passo intermedio a nomi temporanei, perché gli scambi (`a→b`, `b→a`) non perdano file. Il tipo del comando è l'unica cosa condivisa e, se serve, candidato a stare nel core.

**Input:** un prompt in sintassi vim, `s/regex/sostituzione/` (azione `current_folder::StartReplace`), che riusa la modalità testuale del punto 4. L'ambito è, in ordine: file selezionati, file visibili dal filtro, intera cartella.

**UI:** mentre si scrive, un pannello di anteprima mostra `vecchio → nuovo` per i file coinvolti e segnala in rosso i conflitti. `Enter` invia i comandi di rinomina solo se non ci sono conflitti, poi ricarica la cartella. Nessuna modifica avviene prima della conferma. Finché il daemon non è integrato, la UI può eseguire le rinomine direttamente con `std::fs::rename`, nascosto dietro la stessa interfaccia.

## 6. Configurazione utente

**File:** `config.json` nella cartella di configurazione dell'utente (la stessa del keymap, via `ProjectDirs`). È modificato solo a mano: l'interfaccia non lo scrive e non serve una schermata di impostazioni. Come per il keymap, sono ammessi commenti su righe proprie.

**Tre file distinti nella cartella di configurazione:**

| File | Chi lo scrive | Contenuto |
|---|---|---|
| `config.json` | l'utente | comportamento generale dell'app |
| `keymap.json` | l'utente | tasti, già esistente e invariato; resta separato dalla configurazione |
| `markers.json` | l'applicazione | marker (punto 1) |

**Struttura:** un modulo `config` nella UI con una `struct Config` (`serde`, `#[serde(default)]` su ogni campo) e uno `schemars::JsonSchema`, già dipendenza del progetto, che permette di generare uno schema JSON per il completamento nell'editor. Ogni campo ha un valore predefinito, quindi un file mancante, vuoto o incompleto equivale ai default. Come per il keymap, un file illegibile o non valido viene ignorato con un messaggio su `stderr`, senza impedire l'avvio.

**Accesso:** `Config` viene caricata una volta in `main` e salvata come global GPUI (`cx.set_global`), in sola lettura; i componenti la leggono con `cx.global::<Config>()`. Non c'è ricaricamento a caldo nella prima versione: le modifiche valgono al riavvio.

**Impostazioni iniziali previste:**

- `start_folder`: cartella aperta all'avvio (oggi sempre la home, in `main.rs`); accetta `~`, riusando `expand_home`.
- `markers.always_show_hints`: se mostrare sempre le lettere dei marker nel pannello (oggi compaiono solo mentre se ne sceglie uno).
- `sidebar.visible`: stato iniziale della sidebar (oggi sempre visibile).
- `sidebar.width`: larghezza (oggi fissa a 150 px).
- `tabs.show_always`: mostrare la barra dei tab anche con un solo tab.

Altre impostazioni si aggiungono a mano a mano che servono; l'elenco è un punto di partenza, non un impegno.

## 7. Temi e colori (in prospettiva)

I temi non fanno parte del lavoro immediato, ma conviene preparare il terreno così da non dover riscrivere i componenti dopo.

**Passo preparatorio:** i colori smettono di essere costanti. Si definisce `Theme` con gli stessi ruoli di `colors.rs` (`background`, `background_active`, `background_alt`, `background_mark`, `text`, `text_highlighted`, `text_dir`, `border`), caricato in un global GPUI come `Config`. I componenti leggono `cx.global::<Theme>()` al posto di `colors::NOME`. Il tema predefinito scuro è incorporato nel binario, con gli stessi valori di oggi, quindi l'aspetto non cambia.

**Temi dell'utente:** file JSON in `themes/` nella cartella di configurazione, per esempio `themes/nome.json`, con i colori espressi in un formato leggibile (esadecimale `#rrggbb`, convertito in `Hsla` al caricamento). Un tema può definire solo alcuni ruoli e ereditare gli altri dal predefinito, come già fa il keymap. `config.json` sceglie il tema con `theme: "nome"`.

**Perché ora nella configurazione:** il campo `theme` esiste già in `Config` con valore predefinito, così il formato del file non cambia quando i temi arriveranno.

## 8. Metadati dei file e ordinamento

### Metadati

**Letti con l'elenco della cartella.** `load_dir` chiama già `DirEntry::metadata()` per capire se una voce è una cartella, quindi dimensione e date si ottengono senza un accesso in più. `QuickItem` guadagna:

- `size: u64` (per le cartelle non è la dimensione del contenuto: vedi questioni aperte);
- `modified: Option<SystemTime>` e `created: Option<SystemTime>` (`Option` perché non tutti i filesystem forniscono la data di creazione);
- l'estensione si ricava da `file_name`, senza un campo apposito.

Questi dati servono all'ordinamento e restano in memoria insieme agli elementi caricati, in modo che riordinare non richieda di rileggere il disco.

**Letti solo su richiesta.** I metadati più costosi o rari (permessi, proprietario, tipo MIME, dimensioni di un'immagine, destinazione di un link simbolico) non si leggono per tutte le voci: si leggono per l'elemento corrente, quando la preview o la status bar li mostrano. Servono anche a mostrare le informazioni del file nella status bar, voce ancora aperta nel `README`.

**Da verificare:** `DirEntry::metadata()` non segue i link simbolici, quindi un link a una cartella potrebbe oggi comparire come file. Non l'ho provato; va controllato quando si tocca `load_dir`.

### Ordinamento

**Stato:** un solo `SortOrder { key, descending, directories_first }` per tab, in `TabData`, serializzabile (`key` è un enum `Name | Size | Modified | Created | Extension`). Vale per i tre pannelli: cartella corrente, padre e preview. Il valore iniziale viene dalla configurazione (`sort.key`, `sort.descending`, `sort.directories_first`) e si cambia a runtime solo per tab.

**Come si applica:** `load_dir` smette di ordinare (o ordina solo per nome, come ripiego) e l'ordine diventa una funzione `sort_items(&mut [QuickItem], &SortOrder)` che i pannelli chiamano dopo il caricamento. Quando l'ordine cambia, `TabData` emette un nuovo evento `TabEvent::SortChanged`; i pannelli riordinano gli elementi già in memoria, senza rileggere il disco. La selezione è per nome, quindi non si perde nel riordino. Filtro e selezione agiscono dopo l'ordinamento: gli elementi visibili sono il risultato di ordine e poi filtro.

**Keybind:** una sequenza che inizia con `o`, come in ranger, nel contesto `CurrentFolder` del keymap. Il formato con argomenti già esiste:

```json
"o n": ["current_folder::SortBy", { "key": "name" }],
"o s": ["current_folder::SortBy", { "key": "size" }],
"o m": ["current_folder::SortBy", { "key": "modified" }],
"o c": ["current_folder::SortBy", { "key": "created" }],
"o e": ["current_folder::SortBy", { "key": "extension" }],
"o r": "current_folder::ToggleSortReverse",
"o d": "current_folder::ToggleDirectoriesFirst"
```

I tasti sono solo una proposta: l'utente può cambiarli nel proprio `keymap.json`. Ripetere `o` più la stessa lettera può invertire l'ordine, ma per ora lo lascio a `o r`, più esplicito.

**Alternative per lo stato dell'ordine** (scelta da confermare):

| | A. Uno per tab (proposta) | B. Uno per pannello | C. Uno per cartella (nel path cache) |
|---|---|---|---|
| Pro | Un solo campo; i tre pannelli restano coerenti | Massima flessibilità | Ogni cartella ricorda il proprio ordine |
| Contro | Un solo ordine per tutti i pannelli | Tre campi e tasti ambigui: quale pannello cambia? | Più stato, e la preview e il padre cambierebbero ordine da soli |

**Visualizzazione:** la status bar mostra l'ordine attivo (per esempio `sort: size ↓`), ricavato da `TabData`. Le righe possono mostrare dimensione e data in colonne a destra, configurabili in `config.json` (`columns`); è un'aggiunta opzionale.

## 9. Preview

**Componente:** un nuovo `Preview`, terzo pannello di `TabLayout`, a destra della cartella corrente (layout a tre pannelli dell'elenco obiettivi nel `README`). Segue l'elemento selezionato del tab: l'oggetto mostrato si ricava da `tab.path` e `tab.selected`, quindi non serve uno stato duplicato per sapere cosa visualizzare. Si iscrive agli stessi eventi degli altri pannelli (`PathChanged`, `SelectionChanged`, `SortChanged`).

**Contenuto per tipo:**

| Elemento | Preview |
|---|---|
| Cartella | Il suo contenuto, ordinato come gli altri pannelli (`SortOrder` del tab) |
| File di testo | Le prime righe (primi N KB), testo semplice; l'evidenziazione della sintassi è un passo successivo |
| Immagine | L'immagine, con il supporto di GPUI |
| Altro / binario | Riepilogo dei metadati: dimensione, date, tipo, permessi |
| Errore (permessi, file sparito) | Messaggio breve, come in `CurrentFolder` |

**Condivisione con `ParentFolder`:** la preview di una cartella e il pannello del padre mostrano lo stesso tipo di contenuto: un elenco con un elemento evidenziato. Conviene estrarre un componente `FolderPane` (cartella da mostrare, elemento evidenziato, ordine) usato da `ParentFolder` e da `Preview`, invece di scrivere la logica una terza volta.

**Caricamento:** il contenuto di un file si legge fuori dal thread della UI (executor in background di GPUI) e il risultato viene scartato se nel frattempo la selezione è cambiata. Un breve ritardo prima di avviare la lettura evita di leggere ogni file mentre si scorre con `j` premuto. Il contenuto letto vive nel `Preview`, per un solo elemento alla volta: non va in `TabData`, che deve restare serializzabile.

**Visibilità:** un `preview_visible` globale, come `sidebar_visible`, attivabile con un tasto (`ctrl-p` come proposta) e con valore iniziale in `config.json` (`preview.visible`). Altre impostazioni di configurazione: `preview.max_bytes` (quanto del file leggere).

**Core:** riconoscere se un file è di testo e leggerne l'inizio è codice di basso livello sul filesystem, utile anche al daemon (per esempio per generare anteprime in futuro). È un altro candidato per il core, da decidere insieme agli altri.

## 10. Logging

**Obiettivo:** un sistema di log unico, che sostituisce gli `eprintln!` e permette di segnalare gli errori senza interrompere il programma. Per cominciare scrive sul terminale (stderr, la convenzione per i log); in definitiva scrive su disco.

**Struttura:** si usa la facciata `log` (macro `error!`, `warn!`, `info!`, `debug!`) in tutti i crate, così il codice non dipende dalla destinazione. L'inizializzazione, cioè scegliere dove scrivere, sta solo nel binario `quickfiles` e avviene prima di tutto il resto in `main`. Il daemon farà lo stesso nel proprio punto d'ingresso.

**Fasi:**
1. Terminale, con `env_logger` (scrive su stderr per impostazione predefinita) e livello regolabile dalla variabile d'ambiente `RUST_LOG`.
2. File su disco nella cartella dei dati dell'utente (`ProjectDirs::data_dir()` o `state_dir()` su Linux), con rotazione per non crescere senza limite, e il terminale mantenuto durante lo sviluppo.
3. Livello e destinazione in `config.json` (`logging.level`, `logging.file`).

**Errori senza interruzione:** i punti in cui oggi il programma può interrompersi (`unwrap`, `expect`, `panic`) vengono sostituiti da un errore registrato nel log e da un ritorno o un valore di ripiego. Va fatto a mano a mano che si tocca il codice, partendo dai punti già noti nei tab (`tab.path.clone().unwrap()` in `ParentFolder`, `cur_tab()` in `AppState`). Un `panic hook` può scrivere nel log anche gli errori imprevisti.

**Messaggi per l'utente:** gli errori che l'utente deve vedere (per esempio un'operazione fallita) restano una questione di UI, separata dal log. Il log serve a chi indaga.

## 11. Argomenti da riga di comando

**Obiettivo:** avviare quickfiles con parametri, per esempio `q ~/Documents` (apre il percorso indicato) o `q --picker` (usa quickfiles come selettore di file). Per ora si prepara solo la struttura: i parametri si implementano in seguito.

**Struttura:** il crate `clap` (con `derive`) nel solo binario `quickfiles`, che è l'unico a leggere gli argomenti. Una `struct Args` descrive i parametri; `main` la legge prima di creare l'applicazione e passa alla UI solo i valori che servono, non `Args` intera.

**Parametri previsti:**

- `[PATH]` posizionale: cartella da aprire. Ha la precedenza su `start_folder` di `config.json`; accetta `~` e percorsi relativi alla cartella di lancio.
- `--picker`: modalità selettore di file. Alla conferma (`Enter` o un tasto dedicato) scrive i percorsi scelti su stdout, uno per riga, ed esce; con `Esc` esce senza scrivere nulla e con un codice d'uscita diverso da zero. Si appoggia alla selezione del punto 3.

**Nome del comando:** oggi il binario si chiama `quickfiles`. Per `q` basta una sezione `[[bin]] name = "q"` nel `Cargo.toml` del binario, oppure un alias di sistema; da decidere.

**Legame con il logging:** in modalità picker stdout è riservato ai percorsi scelti, quindi i log devono andare su stderr o su file, mai su stdout. È un motivo in più per la scelta del punto 10.

## Ordine di lavoro suggerito

1. ~~Creare `quickfiles_core`~~ (fatto, vuoto).
2. Logging sul terminale con la facciata `log`, subito, così gli errori dei passi successivi non usano `eprintln!`.
3. Modulo `config` e `config.json`, con `start_folder` e `markers.always_show_hints` per cominciare: serve prima di tutto il resto, perché le altre feature aggiungono impostazioni.
4. Marker su `markers.json`, con i marker di default al primo avvio.
5. Sezione Devices nella sidebar (con il componente di sezione condiviso).
6. Selezione dei file.
7. Modalità testuale in `input` e filtro con `/`.
8. Metadati in `QuickItem` e ordinamento (`SortOrder`, evento, keybind `o`).
9. Estrazione di `FolderPane` da `ParentFolder`, poi il pannello `Preview` (prima cartelle e testo, poi immagini e riepilogo dei metadati).
10. Piano di rinomina e anteprima nella UI.
11. Integrazione dei comandi di rinomina con il daemon.
12. `clap` nel binario con `Args` (`[PATH]`, `--picker`) definiti; poi l'apertura del percorso e, dopo la selezione dei file, la modalità picker.
13. Sostituzione delle costanti di `colors.rs` con `Theme`, poi i temi dell'utente.

## Dipendenze nuove

- `clap` (feature `derive`) nel binario.
- `log` in tutti i crate, e `env_logger` (poi un logger su file) nel binario.
- `regex` nella UI (filtro e rinomina).
- `sysinfo` per i dischi.
- Nessuna per la configurazione e i temi: bastano `serde`, `serde_json`, `schemars` e `directories`, già presenti. Per i colori esadecimali basta una piccola funzione di conversione.
- Il formato dei file JSON usa `serde_json`, già presente.

## Questioni aperte

- Cosa sposta davvero nel core (`QuickItem`, `load_dir`, altro).
- Come si identificano i marker di default: lettera fissa o chiave testuale nel file.
- Dove vive il codice dei dischi (UI o core).
- Il filtro deve usare regex o semplice sottostringa? La proposta è regex con ripiego, per coerenza con la sostituzione.
- Il rename deve agire anche sull'estensione, o solo sul nome? Proposta: sull'intero nome, e l'utente scrive la regex di conseguenza.
- La selezione e il filtro devono finire nel file di sessione dei tab? La proposta è di no: sono transitori.
- La configurazione deve essere per-piattaforma o la stessa ovunque? Proposta: stessa, con i percorsi in forma portabile (`~`).
- Ricaricamento a caldo di configurazione e temi: rimandato; da valutare quando ci sarà il daemon (notifiche di modifica ai file).
- Il tema può essere cambiato anche da un comando dell'applicazione, oltre che da `config.json`? Proposta: no, per ora.
- Ordinamento: uno per tab (proposta), per pannello o per cartella?
- Come si ordinano le cartelle per dimensione: per nome tra loro (proposta, nessun calcolo), o per numero di voci, o con la dimensione ricorsiva (costosa, possibile in futuro tramite il daemon)?
- Ripetere il tasto di ordinamento (`o s` due volte) deve invertire l'ordine?
- La preview legge anche file molto grandi o remoti? Proposta: limite in byte configurabile e nessuna preview oltre un certo ordine di grandezza.
- Dove vanno i metadati e la lettura per la preview: UI o core?
- Logging su disco: quale libreria (`fern`, `flexi_logger`, `tracing-appender`), dove e con quale rotazione?
- Nome del comando: binario `q` nel `Cargo.toml` o alias di sistema?
- Picker: in futuro anche come selettore di sistema (per esempio tramite il portale `FileChooser` di xdg-desktop-portal su Linux), o solo da riga di comando?
- Picker: selezione di soli file, sole cartelle o entrambi, e selezione multipla, come opzioni (`--directory`, `--multiple`)?
