package dev.west.hud.space;

import org.joml.Vector3f;

/**
 * Perspektif kamera: dünya noktasını GUI pikseline taşır (dikey görüş açısı, Minecraft gibi).
 * shiftX/shiftY kadrajı kaydırır (sinema objektifi gibi): bakılan nokta ekranın ortası yerine oraya düşer, perspektif eğilmez.
 */
public final class Cam {
    static final float NEAR = .06f;

    public final Vector3f eye = new Vector3f();
    public float fov = 42, shiftX, shiftY, roll;
    final Vector3f f = new Vector3f(0, 0, -1), r = new Vector3f(), u = new Vector3f();
    float cx, cy, k;
    int width, height;

    void lookAt(float x, float y, float z) {
        f.set(x, y, z).sub(eye);
        if (f.lengthSquared() < 1e-8f) f.set(0, 0, -1);
        f.normalize();
    }

    /** Minecraft açılarıyla (derece) */
    void look(float yaw, float pitch) {
        double y = Math.toRadians(yaw), p = Math.toRadians(pitch);
        f.set((float) (-Math.sin(y) * Math.cos(p)), (float) -Math.sin(p), (float) (Math.cos(y) * Math.cos(p)));
        if (Math.abs(f.y) > .9999f) f.set((float) -Math.sin(y) * .01f, f.y, (float) Math.cos(y) * .01f).normalize();
    }

    /** Yön ve görüş açısı değiştikten sonra, çizimden önce çağrılır. */
    void prepare(int w, int h) {
        width = w;
        height = h;
        f.cross(0, 1, 0, r);
        if (r.lengthSquared() < 1e-8f) r.set(1, 0, 0);
        r.normalize();
        r.cross(f, u);
        if (roll != 0) {
            float c = (float) Math.cos(roll), s = (float) Math.sin(roll);
            float rx = r.x * c + u.x * s, ry = r.y * c + u.y * s, rz = r.z * c + u.z * s;
            u.set(u.x * c - r.x * s, u.y * c - r.y * s, u.z * c - r.z * s);
            r.set(rx, ry, rz);
        }
        cx = w / 2f * (1 + shiftX);
        cy = h / 2f * (1 - shiftY);
        k = h / 2f / (float) Math.tan(Math.toRadians(fov) / 2);
    }

    /** out = {x, y, derinlik}; kameranın arkasındaysa false */
    boolean project(float x, float y, float z, float[] out) {
        float px = x - eye.x, py = y - eye.y, pz = z - eye.z;
        float d = px * f.x + py * f.y + pz * f.z;
        if (d < NEAR) return false;
        out[0] = cx + (px * r.x + py * r.y + pz * r.z) / d * k;
        out[1] = cy - (px * u.x + py * u.y + pz * u.z) / d * k;
        out[2] = d;
        return true;
    }

    /** Sonsuzdaki yön (yıldız, bulutsu) */
    boolean projectDir(float x, float y, float z, float[] out) {
        float d = x * f.x + y * f.y + z * f.z;
        if (d < .12f) return false;
        out[0] = cx + (x * r.x + y * r.y + z * r.z) / d * k;
        out[1] = cy - (x * u.x + y * u.y + z * u.z) / d * k;
        out[2] = d;
        return true;
    }

    /** Verilen derinlikte bir dünya biriminin kaç piksel olduğu */
    float scaleAt(float depth) { return k / depth; }

    float depthOf(Vector3f p) { return (p.x - eye.x) * f.x + (p.y - eye.y) * f.y + (p.z - eye.z) * f.z; }

    /** Ekranda (nx, ny ∈ -1…1, yukarı +) ve verilen uzaklıkta duran dünya noktası */
    Vector3f screenPoint(float nx, float ny, float depth, Vector3f out) {
        float px = (width / 2f * (1 + nx) - cx) / k * depth, py = -(height / 2f * (1 - ny) - cy) / k * depth;
        return out.set(eye).add(f.x * depth + r.x * px + u.x * py, f.y * depth + r.y * px + u.y * py, f.z * depth + r.z * px + u.z * py);
    }
}
