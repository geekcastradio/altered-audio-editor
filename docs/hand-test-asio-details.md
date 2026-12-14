# Hand test: ASIO driver details and control panel (Windows, with an ASIO interface)

1. Settings > Audio Devices. Driver: ASIO. Nothing is playing.
2. Press Read Driver Details. Expect the driver's channel counts, buffer range, reported delay and the lists of input and output names as the interface's own driver spells them. If the driver is busy or will not start, a short message says so and nothing else changes.
3. Press a sample rate button (for example 48 kHz). Expect "The driver now runs at ..." and the rate highlighted. Start playback: it plays at that rate.
4. Press Driver Control Panel. The interface's own window opens (it may be behind the app). Close it.
5. Right-click a track header > Input. The channel names now show the driver's names with the number, for example "Host Mic (1)".
6. Start playback, open Settings and press Read Driver Details again: it asks you to stop playback first.
7. Normal playback and recording through ASIO behave exactly as before.
