# Hardware sub-projects

| Board     | Purpose                                         | Design                                         |
|-----------|-------------------------------------------------|------------------------------------------------|
| dock_rev1 | Legacy Tube carrier                             | [KiCad project](dock_rev1/dock_rev1.kicad_pro) |
| dock_rev2 | Low-profile tube carrier with corrected tracing | [KiCad project](dock_rev2/dock_rev2.kicad_pro) |
| rev1      | Boost converter test board                      | [KiCad project](rev1/nixie_rev1.kicad_pro)     |
| rev2      | Four-tube clock motherboard                     | [KiCad project](rev2/nixie_rev2.kicad_pro)     |

## dock_rev1 - Legacy IN-8-2 dock

Legacy two-layer dock carries one wire-ended IN-8-2 tube. Four 1×3, 2.54 mm sockets manufactured at 2024. [Dock release](https://github.com/Coestaris/hw-nixie/releases/tag/dock_rev1)

<img src="https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1-3d-corner.png" alt="Description" width="400">

<details>
<summary>Top and bottom views</summary>

![IN-8-2 dock, top view](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1-3d-top.png)

![IN-8-2 dock, bottom view](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1-3d-bottom.png)

</details>

| File | Download |
| --- | --- |
| Schematic PDF | [dock_rev1-schematic.pdf](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1-schematic.pdf) |
| PCB PDF | [dock_rev1-pcb.pdf](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1-pcb.pdf) |
| Gerbers and drill files | [dock_rev1-gerbers.zip](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1-gerbers.zip) |
| 3D assembly model | [dock_rev1.stpz](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev1/dock_rev1.stpz) |

## dock_rev2 - Corrected IN-8-2 dock

The new revision was developed because of changed plans about side of the lamps assemble: originally they were planned to be mounted at the B.Cu side and pinout was designed for that. But later there were flipped to the F.cu without any pinout change. 

The rev2 also introduces new inter-board connection: using Hirose MDF7-3S type connector for low profile and more safe connection between board, without changing the motherboard [Dock release](https://github.com/Coestaris/hw-nixie/releases/tag/dock_rev2)

<img src="https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2-3d-corner.png" alt="Description" width="400">

<details>
<summary>Top and bottom views</summary>

![IN-8-2 dock, top view](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2-3d-top.png)

![IN-8-2 dock, bottom view](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2-3d-bottom.png)

</details>

| File | Download                                                                                                             |
| --- |----------------------------------------------------------------------------------------------------------------------|
| Schematic PDF | [dock_rev2-schematic.pdf](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2-schematic.pdf) |
| PCB PDF | [dock_rev2-pcb.pdf](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2-pcb.pdf)             |
| Gerbers and drill files | [dock_rev2-gerbers.zip](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2-gerbers.zip)     |
| 3D assembly model | [dock_rev2.stpz](https://github.com/Coestaris/hw-nixie/releases/download/dock_rev2/dock_rev2.stpz)                   |


## rev1 - boost topology test board

Rev1 isolates the high-voltage converter and its control loop for bring-up. The converter uses an XL6007 and a TDK ATB322524 transformer, with an MCP6001 in the control circuit. [Rev1 release](https://github.com/Coestaris/hw-nixie/releases/tag/rev1)

![Rev1 board, perspective view](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-3d-corner.png)

<details>
<summary>Top and bottom views</summary>

![Rev1 board, top view](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-3d-top.png)

![Rev1 board, bottom view](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-3d-bottom.png)

</details>

| File | Download |
| --- | --- |
| Schematic PDF | [nixie_rev1-schematic.pdf](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-schematic.pdf) |
| PCB PDF | [nixie_rev1-pcb.pdf](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-pcb.pdf) |
| Gerbers and drill files | [nixie_rev1-gerbers.zip](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-gerbers.zip) |
| JLCPCB BOM | [nixie_rev1-jlcpcb-bom.csv](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-jlcpcb-bom.csv) |
| JLCPCB placement | [nixie_rev1-jlcpcb-pnp.csv](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1-jlcpcb-pnp.csv) |
| 3D assembly model | [nixie_rev1.stpz](https://github.com/Coestaris/hw-nixie/releases/download/rev1/nixie_rev1.stpz) |

#### Hardware bring-up

The converter started normally, and the enable pin worked as expected. The bulk capacitor footprint limited the choice of high-voltage electrolytics. The only suitable part available for bring-up was a physically large 33 µF electrolytic, which replaced the 2.2 µF part specified in the schematic. The larger capacitance slowed the response to voltage adjustments.

#### Bench test results

- **Output voltage and ripple.** With a load equivalent to 20 kΩ (10 mA at 200 V), the output reached about 240–245 V with approximately 40–50 mV of ripple.
- **Voltage adjustment.** As the control setting increased, the output rose roughly linearly at first, then leveled off in a way that resembled an exponential approach to a limit. Under these test conditions, about 230 V was the practical upper limit for normal regulation.
- **Switching spikes.** At 245 V output, the measured spikes stayed at or below 40 V. This was considered acceptable for the transformer, so the prototype ran without a snubber.

<details>
<summary>Bring-up photos</summary>

![Assembled Rev1 converter with the 33 µF bulk capacitor](../assets/bring-up/rev1-component-side.jpg)

![Solder side of the assembled Rev1 converter](../assets/bring-up/rev1-solder-side.jpg)

</details>

## rev2 - clock motherboard

The USB-C-powered motherboard combines an adjustable high-voltage supply, an STM32U073 controller, and drivers for four plug-in IN-8-2 docks. The MCU controls the display and the high-voltage supply. The driver circuit uses 74HC595 shift registers, ULN2003A arrays, and discrete high-voltage drivers. The assembly model includes the docks, pin headers, and M2 standoffs. [Rev2 release](https://github.com/Coestaris/hw-nixie/releases/tag/rev2)

```mermaid
flowchart LR
  USB[USB-C power] --> Boost[XL6007 high-voltage stage]
  USB --> Logic[Logic supply]
  Logic --> MCU[STM32U073]
  MCU --> Drivers[Shift registers and tube drivers]
  Boost --> Tubes[Four IN-8-2 tube docks]
  Drivers --> Tubes
  MCU --> Boost
```

![Rev2 board, perspective view](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-3d-corner.png)

<details>
<summary>Top and bottom views</summary>

![Rev2 board, top view](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-3d-top.png)

![Rev2 board, bottom view](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-3d-bottom.png)

</details>

| File | Download |
| --- | --- |
| Schematic PDF | [nixie_rev2-schematic.pdf](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-schematic.pdf) |
| PCB PDF | [nixie_rev2-pcb.pdf](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-pcb.pdf) |
| Gerbers and drill files | [nixie_rev2-gerbers.zip](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-gerbers.zip) |
| JLCPCB BOM | [nixie_rev2-jlcpcb-bom.csv](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-jlcpcb-bom.csv) |
| JLCPCB placement | [nixie_rev2-jlcpcb-pnp.csv](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2-jlcpcb-pnp.csv) |
| 3D assembly model | [nixie_rev2.stpz](https://github.com/Coestaris/hw-nixie/releases/download/rev2/nixie_rev2.stpz) |
