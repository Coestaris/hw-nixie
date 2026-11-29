# Mechanical sub-projects

| Model | Purpose | Design |
| --- | --- | --- |
| Clock assembly | Rev2 motherboard with four low-profile docks | [CAD assembly](assembly.sc) |
| Dock Rev2 | Tube carrier and four Hirose MDF7 receptacles | [CAD model](dock_rev2/dock_rev2.sc) · [STEP model](dock_rev2/dock_rev2.stpz) |
| Enclosure | Optional clock housing | [CAD model](enclosure/enclosure.sc) |
| High-voltage shield | Optional cover for the Rev2 boost converter | [CAD source](shield/shield.sc) · [STEP model](shield/shield.stpz) |

### Clock assembly

The assembly has 13 top-level placements that can be selected or hidden individually in SolidCraft. It contains one Rev2 motherboard with its mating headers, four M2 standoffs, four Dock Rev2 carriers and four formed-lead IN-8-2 tubes. The carriers mount on the motherboard's `F.Cu` face with a nominal 3.0 mm gap between the boards. Use the saved `Assembly front` view to see the digit stacks through the glass. The shield and enclosure use relative links to `assembly.sc`.

The formed IN-8-2 model has a hollow glass envelope, ten stacked digit cathodes, a decimal point and a perforated anode. The outer dimensions follow the tube datasheet. The internal geometry is based on photographs. [SolidCraft model](../assets/Nixie/IN-8-2_Formed.sc) · [STEP model](../assets/Nixie/IN-8-2_Formed.stpz) · [Model evidence](../assets/Nixie/IN-8-2_Formed-qa.json)

The [Dock Rev2 KiCad PCB](../hardware/dock_rev2/dock_rev2.kicad_pcb) supplies the board and the four `J1`–`J4` receptacles. The CAD export uses the N1 footprint center as its XY origin and the underside of the PCB as Z zero. SolidCraft measured a 22.86 × 22.86 mm outline and 17 closed solids, including the PCB, four housings and twelve solder tails. Front and back silkscreen are included as surface geometry on the dock and motherboard. See the [dock assembly notes](../hardware/dock_rev2/README.md) for the physical mating headers and tube installation.

### High-voltage shield

CAD files for a minimal safety shield around the Rev2 board’s 200 V boost converter.

![Installed shield from below](../assets/shield/shield-installed.png)

![Shield placement on the underside of the board](../assets/shield/shield-underside.png)
