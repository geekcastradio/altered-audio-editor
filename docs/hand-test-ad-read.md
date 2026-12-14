# Hand test: ad read length warning

1. Add a range marker, change its type to Ad Slot, and set its contracted length to 30 seconds.
2. Make the range 42 seconds long. Export the mix (File > Export). The notice ends with "Ad read length: <name> is 42 s, contracted 30 s."
3. Change the range to 33 seconds and export again. No ad note.
4. A point Ad Slot (no range) gives no note.
