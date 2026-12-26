// Client half of the multiplayer example. Asks for far too much on purpose.
#include <Purna.hpp>
#include <string>

void Start() {
    auto remote = purna::game().GetService("ReplicatedStorage").FindFirstChild("Collect");
    remote.Connect("OnClientEvent", [](const Args& args) {
        purna::Print("granted " + std::to_string(static_cast<int>(args[0].As<float>())));
    });
    remote.Call("FireServer", {1000.0f});
}
