//! Driver controls on top of the ray-cast wheels. Active when `Vehicle.MotorPower` is above
//! zero; otherwise `Force`, `Steer` and `Brake` drive the wheels directly.
use super::*;
use std::collections::btree_map::Entry;

impl World {
    /// Applied before every fixed step so steering ramps smoothly and seat input is live.
    pub(super) fn control_vehicles(&mut self, d: &DataModel) {
        let fixed_dt = self.sim.integration_parameters.dt;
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
            let turn = n("SteerSpeed").max(0.).to_radians() * fixed_dt;
            let grip = n("TireGrip").clamp(0., 100.);
            for (i, wheel) in car.wheels_mut().iter_mut().enumerate() {
                let rear = i >= 2;
                // Positive engine force pushes +Z; the car faces -Z.
                wheel.engine_force = -engine * 0.25;
                let force = if hand && rear { brake_power } else { brake };
                wheel.brake = n("Brake").max(0.).max(force * fixed_dt * 0.25);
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
                let change = (tilt * 40. - roll * 8.) * resist * fixed_dt;
                if change.abs() > 1e-5 {
                    body.set_angvel(spin + forward * change, false);
                }
            }
        }
    }

    /// Draws each wheel as two anchored, non-colliding parts: a tyre and a spoke that shows
    /// the spin. They live in `Workspace` only while the simulation owns the vehicle.
    pub(super) fn show_wheels(&mut self, d: &mut DataModel) {
        let (bindings, vehicles) = (&self.bindings, &self.vehicles);
        self.wheel_parts.retain(|part, wheels| {
            let keep = bindings.wheeled.contains(part) && vehicles.contains_key(part);
            if !keep {
                for (tyre, spoke) in wheels {
                    let _ = d.destroy(*tyre);
                    let _ = d.destroy(*spoke);
                }
            }
            keep
        });
        for &part in &self.bindings.wheeled {
            let (Some(car), Some(link)) = (self.vehicles.get(&part), self.links.get(&part)) else {
                continue;
            };
            if let Entry::Vacant(slot) = self.wheel_parts.entry(part) {
                let Some(wheels) = new_wheels(d, car) else {
                    continue;
                };
                slot.insert(wheels);
            }
            let body = &self.sim.bodies[link.body];
            let turn = *body.rotation();
            for (wheel, &(tyre, spoke)) in car.wheels().iter().zip(&self.wheel_parts[&part]) {
                // Suspension length comes from the last ray; the pose is the current one.
                let drop = wheel.raycast_info().suspension_length;
                let local = wheel.chassis_connection_point_cs + Vector::NEG_Y * drop;
                let at = body.translation() + turn * local;
                let spin = turn
                    * Rotation::from_rotation_y(wheel.steering)
                    * Rotation::from_rotation_x(wheel.rotation);
                for (id, rotation) in [
                    (
                        tyre,
                        spin * Rotation::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    ),
                    (spoke, spin),
                ] {
                    let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
                    let angles = [x, y, z].map(f32::to_degrees);
                    let _ = d.set_property(id, "Position", Value::Vector3(at.to_array()));
                    let _ = d.set_property(id, "Rotation", Value::Vector3(angles));
                }
            }
        }
    }
}

fn new_wheels(
    d: &mut DataModel,
    car: &DynamicRayCastVehicleController,
) -> Option<[(InstanceId, InstanceId); 4]> {
    let ws = d.service(C::Workspace);
    let mut out = vec![];
    for (i, wheel) in car.wheels().iter().enumerate() {
        let r = wheel.radius;
        let mut make = |name: String, size: [f32; 3], shape: usize, color: [f32; 3]| {
            let id = d.create(C::Part, ws).ok()?;
            d.set_name(id, &name).ok()?;
            for (key, value) in [
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                ("CanTouch", Value::Bool(false)),
                ("CanQuery", Value::Bool(false)),
                ("Shape", Value::Enum(shape)),
                ("Size", Value::Vector3(size)),
                ("Color", Value::Color3(color)),
            ] {
                d.set_property(id, key, value).ok()?;
            }
            Some(id)
        };
        let side = ["FrontLeft", "FrontRight", "RearLeft", "RearRight"][i % 4];
        let tyre = make(
            format!("{side}Wheel"),
            [r * 2., r * 0.6, r * 2.],
            2,
            [0.08, 0.08, 0.09],
        )?;
        let spoke = make(
            format!("{side}Spoke"),
            [r * 0.66, r * 1.6, r * 0.25],
            0,
            [0.75, 0.76, 0.8],
        )?;
        out.push((tyre, spoke));
    }
    out.try_into().ok()
}
