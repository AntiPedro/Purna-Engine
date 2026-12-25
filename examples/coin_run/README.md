# Coin Run

A small game written only in C++: collect five coins, avoid the red chaser, restart with the button.

    cargo run -p purna -- examples/coin_run            # play
    cargo run -p purna -- build examples/coin_run out/coinrun   # package (copies the sounds)

`*.server.cpp` files become server Scripts and `*.client.cpp` files LocalScripts.
Move with WASD, jump with Space, hold the right mouse button to look around.

The sounds are generated sine tones, released under CC0.
