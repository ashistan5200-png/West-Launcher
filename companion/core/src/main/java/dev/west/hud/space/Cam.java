package dev.west.hud.space;

import org.joml.Vector3f;

/** Perspektif kamera: dünya noktasını GUI pikseline taşır (dikey görüş açısı, Minecraft gibi). */
public final class Cam {
    public final Vector3f eye = new Vector3f(), target = new Vector3f();
    public float roll, fov = 40;

    private final Vector3f f = new Vector3f(), r = new Vector3f(), u = new Vector3f();
    private float cx, cy, k;

    Cam set(Cam o) {
        eye.set(o.eye);
        target.set(o.target);
        roll = o.roll;
        fov = o.fov;
        return this;
    }

    Cam set(float ex, float ey, float ez, float tx, float ty, float tz, float fov) {
        eye.set(ex, ey, ez);
        target.set(tx, ty, tz);
        this.fov = fov;
        roll = 0;
        return this;
    }

    Cam lerp(Cam a, Cam b, float t) {
        a.eye.lerp(b.eye, t, eye);
        a.target.lerp(b.target, t, target);
        roll = Ease.lerp(a.roll, b.roll, t);
        fov = Ease.lerp(a.fov, b.fov, t);
        return this;
    }

    /** Ekran boyutu değişince ve her karede projeksiyondan önce çağrılır. */
    void prepare(int width, int height) {
        target.sub(eye, f).normalize();
        f.cross(0, 1, 0, r);
        if (r.lengthSquared() < 1e-6f) r.set(1, 0, 0);
        r.normalize();
        r.cross(f, u);
        if (roll != 0) {
            float c = (float) Math.cos(roll), s = (float) Math.sin(roll);
            Vector3f nr = new Vector3f(r).mul(c).add(new Vector3f(u).mul(s));
            u.mul(c).sub(new Vector3f(r).mul(s));
            r.set(nr);
        }
        cx = width / 2f;
        cy = height / 2f;
        k = (height / 2f) / (float) Math.tan(Math.toRadians(fov) / 2);
    }

    /** out = {x, y, derinlik}; kameranın arkasındaysa false */
    boolean project(float x, float y, float z, float[] out) {
        float px = x - eye.x, py = y - eye.y, pz = z - eye.z;
        float d = px * f.x + py * f.y + pz * f.z;
        if (d < 0.15f) return false;
        out[0] = cx + (px * r.x + py * r.y + pz * r.z) / d * k;
        out[1] = cy - (px * u.x + py * u.y + pz * u.z) / d * k;
        out[2] = d;
        return true;
    }

    /** Yön vektörünü (sonsuzdaki nokta: yıldız, bulutsu) ekrana taşır */
    boolean projectDir(float x, float y, float z, float[] out) {
        float d = x * f.x + y * f.y + z * f.z;
        if (d < 0.2f) return false;
        out[0] = cx + (x * r.x + y * r.y + z * r.z) / d * k;
        out[1] = cy - (x * u.x + y * u.y + z * u.z) / d * k;
        out[2] = d;
        return true;
    }

    /** Verilen derinlikte bir dünya biriminin kaç piksel olduğu */
    float scaleAt(float depth) { return k / depth; }

    /** Ekranda (nx, ny ∈ -1…1, yukarı +) ve verilen uzaklıkta duran dünya noktası */
    Vector3f screenPoint(float nx, float ny, float depth, int width, int height, Vector3f out) {
        prepare(width, height);
        float hh = depth * (float) Math.tan(Math.toRadians(fov) / 2), hw = hh * width / height;
        return out.set(eye).add(f.x * depth, f.y * depth, f.z * depth)
                .add(r.x * hw * nx, r.y * hw * nx, r.z * hw * nx)
                .add(u.x * hh * ny, u.y * hh * ny, u.z * hh * ny);
    }

    float depthOf(Vector3f p) { return (p.x - eye.x) * f.x + (p.y - eye.y) * f.y + (p.z - eye.z) * f.z; }
}
