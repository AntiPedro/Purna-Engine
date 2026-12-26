// A drivable car. I/K: throttle and reverse, J/L: steer, Space: handbrake. Sitting in the
// chassis (a VehicleSeat) also drives it with WASD.
#include <Purna.hpp>

static Instance vehicle;

void Start() {
    auto car = Instance::New("VehicleSeat", purna::workspace());
    car.Set("Name", "Car");
    car.Set("Anchored", false);
    car.Set("Position", Vector3(20, 3, 0));
    car.Set("Size", Vector3(4, 1, 7));
    vehicle = Instance::New("Vehicle", car);
    vehicle.Set("Name", "Vehicle");
    vehicle.Set("MotorPower", 900.0f);
    vehicle.Set("BrakePower", 1500.0f);
    vehicle.Set("MaxSteerAngle", 30.0f);
    vehicle.Set("SteerSpeed", 90.0f);
    vehicle.Set("MaxSpeed", 60.0f);
    vehicle.Set("RollResistance", 2.0f);
}

void Update(float) {
    auto input = purna::game().GetService("UserInputService");
    auto held = [&](const char* key) { return input.Call("IsKeyDown", {key}).As<bool>(); };
    vehicle.Set("Throttle", (held("I") ? 1.0f : 0.0f) - (held("K") ? 1.0f : 0.0f));
    vehicle.Set("Steering", (held("L") ? 1.0f : 0.0f) - (held("J") ? 1.0f : 0.0f));
    vehicle.Set("HandBrake", held("Space"));
}
