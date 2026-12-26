//! Driver controls on top of the ray-cast wheels. Active when `Vehicle.MotorPower` is above
//! zero; otherwise `Force`, `Steer` and `Brake` drive the wheels directly.
use super::*;

impl World {
    /// Applied before every fixed step so steering ramps smoothly and seat input is live.
    pub(super) fn control_vehicles(&mut self, d: &DataModel) {
        for &(part, id) in &self.bindings.drivers {
            let n = |key| match d.property(id, key) {
                Some(Value::Number(n)) if n.is_finite() => (*n as f32).clamp(-1e6, 1e6),
                _ => 0.,
            };
            let motor = n("MotorPower").max(0.);
            if motor == 0. {
                continue;
            }
            let (Some(car), Some(link)) = (self.vehicles.get_mut(&part), self.links.get(&part))
            else {
                continue;
            };
            // A seated driver wins over the script inputs.
            let input = |seat_key, key| {
                let seat = match d.property(part, seat_key) {
                    Some(Value::Number(n)) if d.class(part) == Some(C::VehicleSeat) => *n as f32,
                    _ => 0.,
                };
                if seat != 0. { seat } else { n(key) }.clamp(-1., 1.)
            };
            let throttle = input("Throttle", "Throttle");
            let steer = input("Steer", "Steering");
            let hand = d.property(id, "HandBrake") == Some(&Value::Bool(true));
            let body = &mut self.sim.bodies[link.body];
            let rotation = *body.rotation();
            let speed = body.linvel().dot(rotation * Vector::NEG_Z);
            let top = n("MaxSpeed").max(0.);
            let brake_power = n("BrakePower").max(0.);
            let reversing = throttle * speed < 0. && speed.abs() > 0.5;
            let limited = top > 0. && throttle * speed >= top;
            let engine = if hand || reversing || limited {
                0.
            } else {
                throttle * motor
            };
            let brake = if reversing {
                brake_power
            } else if throttle == 0. {
                // Engine braking, enough to hold a parked car.
                brake_power * 0.1
            } else {
                0.
            };
            let target = -steer * n("MaxSteerAngle").clamp(0., 60.).to_radians();
            let turn = n("SteerSpeed").max(0.).to_radians() * STEP;
            let grip = n("TireGrip").clamp(0., 100.);
            for (i, wheel) in car.wheels_mut().iter_mut().enumerate() {
                let rear = i >= 2;
                // Positive engine force pushes +Z; the car faces -Z.
                wheel.engine_force = -engine * 0.25;
                let force = if hand && rear { brake_power } else { brake };
                wheel.brake = n("Brake").max(0.).max(force * STEP * 0.25);
                wheel.friction_slip = if hand && rear { grip * 0.3 } else { grip };
                if !rear {
                    wheel.steering += (target - wheel.steering).clamp(-turn, turn);
                }
            }
            if throttle != 0. || steer != 0. || hand {
                body.wake_up(true);
            }
            let resist = n("RollResistance").clamp(0., 10.);
            if resist > 0. && !body.is_sleeping() {
                // Damp roll and push the roof back up; yaw and pitch stay with the solver.
                let forward = rotation * Vector::Z;
                let tilt = (rotation * Vector::Y).cross(Vector::Y).dot(forward);
                let spin = body.angvel();
                let roll = spin.dot(forward);
                let change = (tilt * 40. - roll * 8.) * resist * STEP;
                if change.abs() > 1e-5 {
                    body.set_angvel(spin + forward * change, false);
                }
            }
        }
    }
}
