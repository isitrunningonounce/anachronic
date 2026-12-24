# Anachronic 1.0.0

An improved version of [Vodka](https://git.vodka.build/skuza/vodka) 0.9.2 for PCs with an NVIDIA RTX graphics card.

> [!IMPORTANT]
> **This is an unofficial, fan-made version.** It is not made or supported by the Vodka team. The only official Vodka site is [vodka.build](https://vodka.build/). Please don't report problems with this version to them: [report them here](https://git.gtahub.st/LITH/anachronic/issues) instead.

**[Join the Anachronic server](https://fluxer.gg/FYBn33EA)** for updates, downloads and help.

## What's better

| | |
|---|---|
| **Raw reflections** | Sharper, fuller reflections. Replaces the Raw reflections in Vodka 0.9.2. Bright clouds no longer turn into black blobs. |
| **Roughness fix** | Worn shiny surfaces (painted walls, leather, brushed metal) no longer break into hard white flakes. |
| **Less ghosting** | The earlier shadow fix left a trail behind moving cars, so it is taken out. The dotted patches on walls near objects, which it removed, can be seen again. |
| **New look** | The launcher, the F10 menu and the F9 panel have Anachronic's name, logo and colours. |

## Before and after

Left: official Vodka 0.9.2. Right: with these fixes, taken on the earlier version v0.9.2-fixes.1. The notes on the pictures were drawn by hand.

**Water at sunset.** The dark hole around the sun's reflection is gone.

![Water at sunset, before and after](.github/assets/before-after-1-water-at-sunset.jpg)

**The same problem seen from under the map,** where it shows best.

![Water seen from under the map, before and after](.github/assets/before-after-2-water-from-below.jpg)

## Download

**Pick one:**

| Do you have Vodka? | Download |
|---|---|
| **Yes** (0.9.0, 0.9.1, 0.9.2 or v0.9.2-fixes.1) | [**UPDATE**](https://git.gtahub.st/LITH/anachronic/releases/download/v1.0.0/Anachronic-1.0.0-UPDATE.zip) (22 MB) |
| **No, I'm new** | [**FRESH INSTALL part 1**](https://git.gtahub.st/LITH/anachronic/releases/download/v1.0.0/Anachronic-1.0.0-FRESH-INSTALL-part-1-of-2.zip) **and** [**part 2**](https://git.gtahub.st/LITH/anachronic/releases/download/v1.0.0/Anachronic-1.0.0-FRESH-INSTALL-part-2-of-2.zip) (13 MB each, you need both) |

You need Windows 10 or 11, an **NVIDIA RTX** card with 8 GB or more, and your own copy of the game. No game files are included here.

## I already have Vodka: update

1. Close the game and the launcher.
2. Unzip the UPDATE zip into any folder that is **not** your Vodka folder.
3. Double-click **Update my Vodka.cmd**. It finds your Vodka by itself.

Your saves, settings, mods and shader cache stay. Now [turn it on](#turn-it-on).

**Want your old version back?** Double-click **Undo the update.cmd**. Your old files are kept for this.

## I'm new: fresh install

1. Make a new, empty folder, for example `C:\Anachronic`. Not inside the game's own folder.
2. Right-click part 1, choose **Extract All** and pick that folder. Do the same with part 2, into the **same** folder.
3. Check that `vodka.exe` and `vodka-launcher.exe` are next to each other in it.
4. Start **vodka-launcher.exe** and choose your game folder when it asks. It downloads the other parts it needs.
5. Press **Play**. The first start takes longer because shaders are prepared once.

Now [turn it on](#turn-it-on).

## Turn it on

In the game press **F10** and set these, then **close the game and start it again**:

1. Upscaler: **DLSS**, with **Ray Reconstruction** on
2. **Raw reflections**: On

The roughness fix works when Raw reflections is on.

## Questions

**Why are the files still called vodka.exe and vodka-launcher.exe?**
So that your saves, settings and shortcuts keep working. The launcher opens as Anachronic.

**Windows warns about an unknown app.**
The files are not signed, so Windows doesn't know them. You can compare your download with [SHA256SUMS.txt](https://git.gtahub.st/LITH/anachronic/releases/download/v1.0.0/SHA256SUMS.txt): in PowerShell, type `Get-FileHash` and a space, drag the zip into the window and press Enter.

**How do I get new versions?**
From this page. The launcher does not update itself, so it can't replace Anachronic with the official Vodka by accident.

**"No Vodka found" when I update.**
Start your Vodka launcher once, close it and try again.

**Is it slower?**
In our test at one busy spot in the city, on one PC, it ran at the same speed as Vodka 0.9.2.

**"RT Ultra" and "Full-detail reflections" do nothing.**
Right. Raw reflections does their job in this version. The menus still show them.

**The picture looks wrong after I changed the DLSS mode or resolution several times.**
Restart the game.

**AMD?**
Raw reflections needs an NVIDIA RTX card. This version was not tested on AMD.

## Good to know

- The reflection changes were tested in the game. The new launcher look is brand new, so if something looks or runs wrong, please say so.
- Still there: now and then a small light flicker on leather and metal.

## Report a problem

[Open an issue](https://git.gtahub.st/LITH/anachronic/issues) and say what you saw and where in the game, your graphics card, and whether it also happens with Raw reflections off. A screenshot helps a lot.

## For developers

The code is based on [skuza/vodka](https://git.gtahub.st/skuza/vodka) at tag `v0.9.2`. All changes are in the commits after that tag on [`main`](https://git.gtahub.st/LITH/anachronic/commits/branch/main). Vodka's own readme, with build steps, is in [README-VODKA.md](README-VODKA.md).

## Credits

- **[Vodka](https://git.vodka.build/skuza/vodka)** by skuza and contributors. [The full list](README-VODKA.md#license-and-credits).
- **Raw reflections:** originally by [Foxhound](https://github.com/readmet3xt-lab), carried on in [larp-more-better](https://github.com/larp-more-better/larp-more-better), brought to Vodka by freyandere (pull request #5090).
- **Roughness fix:** after luoshengjin's change to [Darner](https://git.gtahub.st/TrustNo1/Darner) (#1088).
- **Black blob fix:** after reports and fixes in larp-more-better (#416), by its maintainer and nakedirony.

License: [GPL-3.0-or-later](LICENSE).
