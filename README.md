# Nixie clock

This USB-powered clock drives four IN-8-2 nixie tubes. The project includes all CAD files needed to build the clock.

- [Hardware](hardware/) includes two revisions of the IN-8-2 tube dock, a boost converter test board, and a clock motherboard.
- [Software](software/) contains Rust firmware for the motherboard’s STM32U0 microcontroller. It multiplexes the tube display, handles user input, and keeps time using the on-chip real-time clock.
- [Mechanical](mechanical/) contains the full clock assembly and CAD models for an optional enclosure and high-voltage shield.
- [Simulation](sim/) contains circuit models, simulation runners, and test cases for the Rev1 boost converter and the Rev2 clock motherboard.
