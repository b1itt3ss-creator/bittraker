<p align="center">
  <img src="docs/img/en/capa.jpg" alt="Bittraker: what you're missing for 100%, marked on the game's own map" width="100%">
</p>

<p align="center">
  <a href="https://github.com/madebybit/bittraker/releases/latest"><img alt="Version" src="https://img.shields.io/github/v/release/madebybit/bittraker?style=for-the-badge&label=version&color=e0a03c&labelColor=0b0b0e"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20and%2011-e0a03c?style=for-the-badge&labelColor=0b0b0e">
  <img alt="Made with Rust" src="https://img.shields.io/badge/made%20with-Rust-e0a03c?style=for-the-badge&labelColor=0b0b0e">
  <a href="LICENSE"><img alt="GPL-3.0 license" src="https://img.shields.io/badge/license-GPL--3.0-e0a03c?style=for-the-badge&labelColor=0b0b0e"></a>
</p>

<h3 align="center">
  <a href="https://github.com/madebybit/bittraker/releases/latest/download/Bittraker.zip">Download Bittraker</a>
</h3>

<p align="center"><b>English</b> · <a href="README.pt-BR.md">Português</a></p>

> [!WARNING]
> **Bittraker is in beta and incomplete.** Many features are still missing, and what is already here may have bugs or change from one version to the next. Found a problem? Open an [issue](https://github.com/madebybit/bittraker/issues).

Works with **Elden Ring**, **Dark Souls Remastered**, **Dark Souls II**, **Dark Souls III**, **Baldur's Gate 3**, **Cyberpunk 2077** and **Abiotic Factor**.

Bittraker reads your save, works out which Steam achievements you're missing and shows the way to them. When you press **Play** in it, what's missing appears **inside the game**: on the map, on the minimap and in a note with your next step.

- **Reads your save by itself.** Items picked up, bosses beaten and quests finished get marked without you doing anything.
- **Uses the game's own map.** No second screen: the pins sit on top of the map you already open. Where the game has none, as in Dark Souls, Bittraker draws one.
- **Leaves the game alone.** Nothing is written to its folder or to your save. Started from Steam, it's the original game.
- **Installs only what you play.** Each game is a module of about 1 MB.
- **Updates itself.** The program and the installed games follow the latest version published here.
- **Speaks English and Portuguese.** It follows the language of your Windows, and you can switch at any time.

## Is it safe?

**Can I get banned?** Bittraker is made to keep you away from that, but it's an independent project and nobody can promise it on a studio's behalf.

- **Elden Ring** starts offline, without Easy Anti-Cheat. If the anti-cheat shows up, Bittraker closes the game.
- **Dark Souls I, II and III** start with the game's network access closed.
- **Baldur's Gate 3, Cyberpunk 2077 and Abiotic Factor** start as usual. Their installs don't include an anti-cheat.
- **To play online**, close the game and start it from Steam. Nothing is written to the game's folder, so it's the original game. If there's a forgotten mod in there, Bittraker warns you.

**Is it a virus?** No, and you don't have to take my word for it: all the code is here, and you can [build it yourself](docs/DESENVOLVIMENTO.md) (guide in Portuguese). Windows may warn that the publisher is unknown because the program isn't digitally signed. Some antivirus programs are also wary of it because the overlay is a DLL loaded into the running game. Download it only from this page.

**What about my save?** It's only read, never changed.

## A map for Dark Souls I, II and III

![The maps Bittraker draws: Firelink Shrine in Dark Souls Remastered, Majula in Dark Souls II and the Cemetery of Ash in Dark Souls III](docs/img/souls.jpg)

None of the three has a map. Bittraker builds one from the game's own levels, on your PC: every area seen from above, split by floor, with the real ground, walls and stairs.

| | Dark Souls Remastered | Dark Souls II: Scholar of the First Sin | Dark Souls III |
|---|---|---|---|
| Areas | 17 | 26 | 20 |
| Points | 572 | 1,080 | 929 |
| On the map | bonfires, bosses, items, shops and characters | bonfires, bosses and items | bonfires and items |

- **Inside the game.** `M` opens the map with the game running. The blue marker is you, and the beam shows where the camera is looking.
- **A step for each achievement.** Which bonfire to leave from, what to go past and where the entrance is. A green mark sits at the place, with the distance.
- **Your save marks what's done.** Lit bonfires and collected items get crossed off by themselves. So do bosses in the Remastered; in Dark Souls II you tick them by hand.
- **Always offline.** Bittraker closes the game's network access before it starts.
- **Borderless window** in the video options of Dark Souls II and III, which the games don't have.

![The Forest of Fallen Giants on the in-game map, with the category menu](docs/img/souls-mapa.jpg)

The map is optional. Click **Build map** and pick the quality: in Dark Souls III, from 1x (30 MB, about a minute) to 4x (310 MB, about 4 minutes). It's built only once.

## Inside the game

The in-game captures on this page were taken with the game and Bittraker in Portuguese. In English, everything Bittraker draws is in English.

### Elden Ring

![Elden Ring's map with Bittraker's pins, the category panel and an item card](docs/img/er-no-jogo.jpg)

Open the map and the pins are already there, on all three layers: surface, underground and Realm of Shadow. Point the cursor at one to see what it is, how to get it, how far it is and which grace is closest. The panel on the left turns each category on and off.

Off the map, a green dot on the game's compass points to the current stage of your step, with the distance. The panel in the corner says who to talk to or where to go now, what has to come first and whether the quest is still possible in this cycle.

### Baldur's Gate 3

![Baldur's Gate 3's map with Bittraker's category menu](docs/img/bg3-no-jogo.jpg)

The points show up on the big map and on the minimap. If your next step is out of view, an arrow at the edge points to it.

### Abiotic Factor

The game has no map, so Bittraker draws one from the levels themselves, seen from above and split by floor. `M` opens and closes it. Off the map, a green marker sits where your step is, with the distance; if the step is in another sector, it leads to the right portal.

### Cyberpunk 2077

The map is Night City itself, photographed from above from the 3D model the game uses for its own map. In the game, the points and the category menu show on the game’s own map (`M`). Off the map, a green marker sits where your step is, with the distance.

## Supported games

| | Elden Ring | Baldur's Gate 3 | Cyberpunk 2077 | Abiotic Factor | Dark Souls III | Dark Souls II | Dark Souls Remastered |
|---|---|---|---|---|---|---|---|
| Achievements | 42 | 54 | 57 | 53 | 43 | 38 | 41 |
| Points on the map | 6,194 | 7,753, across 124 regions | nearly 19,000, across Night City and Dogtown | 16,878, across 35 sectors and worlds | 929, across 20 areas | 1,080, across 26 areas | 572, across 17 areas |
| Route | 68 steps, from Castle Morne to the three endings | 97 steps, from the prologue to act 3 | 124 steps, from the heist to every ending, with Phantom Liberty | 115 steps, from arrival to the end of the story and the collections | 42 steps, from the first boss to the three endings and the collections | 37 steps, from the first death to the collections | 40 steps, from the first bonfire to both endings and the collections |
| Also has | items, collections, a card for every point | items, quests, shops, bosses, companions | iconic weapons, vehicles, clothes, shards, journal | items, recipes, compendium, emails, fish, trades | items, bonfires, a card for every point | items, bonfires, bosses | items, bonfires, bosses, shops and characters |
| Overlay | DirectX 12 | DirectX 11 | DirectX 12 | DirectX 12 | DirectX 11 | DirectX 11 | DirectX 11 |
| Progress | live, when started from Bittraker | every time the game saves | live, when started from Bittraker | every time the game saves | live, when started from Bittraker | every time the game saves; you tick the bosses | every time the game saves |
| How it starts | offline, without Easy Anti-Cheat | directly, without the Larian launcher | directly, without the CD Projekt launcher | directly | offline: Bittraker closes the game's network access | offline: Bittraker closes the game's network access | offline: Bittraker closes the game's network access |

**In the next version**, already in the code: progress shows up live in all seven games when started from Bittraker, and Dark Souls II bosses get marked by themselves. The save still covers whatever isn't read live.

## The library

<img src="docs/img/en/biblioteca.jpg" alt="The library: Elden Ring installed, in color, and Baldur's Gate 3 in gray, with the Install button" width="760">

In color, what's installed in Bittraker; in gray, what isn't yet. **Install** downloads the module and builds the map and icons from the game on your PC, in a minute or two. **Remove** frees the space and keeps your marks, in case you come back.

## Updates

When it opens, and every 6 hours while the window is open, Bittraker looks for a new version here on GitHub and downloads it in the background. Once it's ready, an **Update** button appears at the top of the window. If you don't click it, the update goes in the next time the program opens. Nothing is swapped while you play.

Each game has its own version, shown next to its name in the library. When a fix is for one game only, Bittraker downloads just that game, on its own and without restarting.

Your marks, notes and colors stay as they are. If the swap fails, the previous version is put back.

## In the window

| | |
|---|---|
| ![Interactive map of Elden Ring](docs/img/en/er-mapa.jpg) | ![Map of Rivington in Baldur's Gate 3](docs/img/en/bg3-mapa.jpg) |
| **Map** with filters, search, regions and your own points, with notes | **Floors and regions** kept apart, like in the game |
| ![List of items](docs/img/en/er-itens.jpg) | ![Customize colors panel](docs/img/en/cores.jpg) |
| **Items** by category: what you have and what's missing | **Colors** your way: ready-made palettes, glass, texts and your own |

There are four layouts, light or dark:

<p align="center"><img src="docs/img/en/layouts.svg" alt="The Stage, Frame, Side and Wall layouts, and light mode, one after the other" width="860"></p>

## How to install

1. Download [`Bittraker.zip`](https://github.com/madebybit/bittraker/releases/latest/download/Bittraker.zip) and extract it to a folder of yours. Avoid `Program Files`: it keeps its data next to the program.
2. Open `Bittraker.exe`. The library shows up the first time.
3. Click **Install** on the games you have on Steam.
4. Press **Play**. The overlay only exists when the game is started from here. The arrow next to the button turns the interactive map, the steps and, in Dark Souls II and III, the borderless window on or off.

You need 64-bit Windows 10 or 11 and Steam with the game installed.

On a Windows set to Portuguese, Bittraker opens in Portuguese; on any other, in English. To change it, press `Ctrl+T` and pick the language at the bottom of the panel.

> [!NOTE]
> The program isn't digitally signed, so Windows may warn that the publisher is unknown. The overlay is a DLL loaded into the game, and some antivirus programs are suspicious of that. All the code is here for you to check or [build yourself](docs/DESENVOLVIMENTO.md) (guide in Portuguese).

## Shortcuts

| In Bittraker | |
|---|---|
| `Ctrl+B` | Library |
| `Ctrl+K` | Search for a step, achievement, item or look |
| `Ctrl+T` | Change the look and the language |
| `Ctrl+R` | Report a problem |

| In Elden Ring | Keyboard | Controller |
|---|---|---|
| Find the next step on the map; again, its other stages (who to talk to, where to go) | `F7`, then open the map | `R3` + `↓` |
| Previous and next step | `F9` and `F10` | `R3` + `←` and `→` |
| Overlay size: short line, panel, only the dot on the compass, nothing | `F8` | `R3` + `↑` |
| On the map, go from a point inside a dungeon to its entrance | click the pin | `A` on the pin |
| Back from the entrance to the point | `F8` | `R3` + `↑` |
| Categories, with the map open | `Tab` | `L3` |
| Mark the point under the cursor as done | `V` | first line of the panel |

| In Baldur's Gate 3 | |
|---|---|
| `End` | What to mark: everything, only the step, nothing |
| `Delete` and `Shift+Delete` | Next step and previous step |
| `Insert` | Overlay size; on the big map, collapses the menu |

| In Cyberpunk 2077 | |
|---|---|
| `M` | Opens the game’s own map, with the points and the category menu |
| `Delete` and `Shift+Delete` | Next step and previous step |
| `Insert` | Overlay size; on the map, collapses the menu |

| In Abiotic Factor | |
|---|---|
| `M` | Opens and closes the map |
| `Delete` and `Shift+Delete` | Next step and previous step |
| `Insert` | Overlay size; on the map, collapses the menu |

## Questions

<details>
<summary><b>Does it unlock achievements for me?</b></summary>

No. It shows what's missing and where it is. The game unlocks the achievement, once you do what it asks for.
</details>

<details>
<summary><b>Does it work with a controller?</b></summary>

In Elden Ring, yes. In Baldur's Gate 3, Cyberpunk 2077 and Abiotic Factor the overlay shortcuts are keyboard and mouse only.
</details>

<details>
<summary><b>Does my data go anywhere?</b></summary>

No. The program uses the internet to look for and download versions and modules here on GitHub, and to show achievement icons and covers that come from Steam.
</details>

<details>
<summary><b>Can I ask for another game?</b></summary>

Yes: open an [issue](https://github.com/madebybit/bittraker/issues). Each game needs a save reader and a map reader, so only games with real support enter the library. The [development guide](docs/DESENVOLVIMENTO.md#adicionar-um-jogo) (in Portuguese) shows the way if you want to make one.
</details>

## Under the hood

| Folder | What it is |
|---|---|
| [`janela`](janela) | The window, drawn by the graphics card |
| [`nucleo`](nucleo) | The program behind it: save readers, library, updater |
| [`overlay`](overlay) | The DLL drawn inside the game |
| [`extrator`](extrator), [`extrator-bg3`](extrator-bg3) and [`extrator-abf`](extrator-abf) | Read the installed game and build the map, items and icons |
| [`larian`](larian) and [`unreal`](unreal) | Read the formats of Baldur's Gate 3 and Unreal Engine 5 |
| [`jogos`](jogos) | Route, collections and tips for each game |
| [`idioma`](idioma) | The texts in English |

Building, formats and how to add a game: [docs/DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md), in Portuguese.

## License and credits

Code under [GPL-3.0](LICENSE). The overlay uses [hudhook](https://github.com/veeenu/hudhook), and the Elden Ring reader uses `fromsoft-formats`; the full list is in [LICENCAS-DE-TERCEIROS.txt](LICENCAS-DE-TERCEIROS.txt).

A fan project, not affiliated with FromSoftware, Bandai Namco, Larian Studios, Wizards of the Coast, Deep Field Games, Playstack or Valve. Names, art and maps shown in the images belong to their owners. The downloads don't include anything extracted from the games: the map and icons are built on your PC, from your own copy.
