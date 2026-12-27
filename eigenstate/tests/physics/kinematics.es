# Constant acceleration from rest-plus-speed: v = u + a t and s = u t + a t^2 / 2.
# Every quantity is given with its unit, and each definition is dimension-checked.
mind kinematics

given start_speed = 3 m/s
given accel = 9.8 m/s^2
given elapsed = 2 s

define end_speed = start_speed + accel * elapsed
define distance = start_speed * elapsed + 0.5 * accel * elapsed^2

ask end_speed : m/s
ask distance : m
end
