# Dock Rev 2 · IN-8-2 tube carrier

The routed PCB passes the JLCPCB bare-board fabrication gate with four approved back-silkscreen exceptions. [KiCad project](dock_rev2.kicad_pro) · [Warning exceptions](release-warning-suppressions.json)

## Assembly

- Mount the dock on the motherboard’s `F.Cu` face. Point `FRONT` and the tube digits toward `SW1`–`SW3`. The missing tube lead faces the rear. Insert the marked anode lead into pad 13 beside `A`. [Rev 2 motherboard](../rev2/nixie_rev2.kicad_pro)
- Install four Hirose `MDF7-3S-2.54DSA(96)` receptacles on the dock’s `F.Cu` face and use `MDF7-3P-2.54DSA(96)` headers on the motherboard. Use independent support to set a **3.0 mm** gap between the PCB faces. Check connector seating and solder-joint clearance on the assembled boards. [Hirose MDF7 catalog](../../assets/Connector_IDC/MDF7-3S-2.54DSA%252896%2529.pdf)
- Form the twelve tube leads inward to the footprint pattern, with the glass base **6.0 mm** above the dock and the leads entering vertically. Solder from below and trim the leads to clear the motherboard. [Tube footprint](dock_rev2.pretty/IN-8-2_Formed.kicad_mod) · [Formed tube model](../../assets/Nixie/IN-8-2_Formed.stpz)
