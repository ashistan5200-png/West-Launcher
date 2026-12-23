package dev.west.hud.space;

import org.joml.Matrix4f;
import org.joml.Vector3f;

/** Oyuncunun kendi skiniyle eklemli 3B modeli. Ölçü: 1 birim = 1 blok, ayaklar orijinde, +z'ye bakar. */
final class Figure {
    static final int HEAD = 0, BODY = 1, RARM = 2, LARM = 3, RLEG = 4, LLEG = 5;
    private static final float PX = 1f / 16f;

    /** Eklem açıları (radyan): parça × {x, y, z} */
    static final class Pose {
        final float[][] a = new float[6][3];

        Pose set(int part, float x, float y, float z) {
            a[part][0] = x;
            a[part][1] = y;
            a[part][2] = z;
            return this;
        }

        Pose clear() {
            for (float[] p : a) java.util.Arrays.fill(p, 0);
            return this;
        }

        Pose blend(Pose to, float t) {
            for (int i = 0; i < 6; i++)
                for (int j = 0; j < 3; j++) a[i][j] += (to.a[i][j] - a[i][j]) * t;
            return this;
        }
    }

    /** Uzayda süzülme: kollar ve bacaklar farklı periyotlarla, gecikmeli salınır */
    static void idle(Pose p, float t, float lookYaw, float lookPitch) {
        float s1 = sin(t * 1.7f), s2 = sin(t * 1.7f - .9f), s3 = sin(t * 1.19f);
        p.set(HEAD, -lookPitch + .05f * s2, lookYaw, .04f * s3);
        p.set(BODY, .03f * s1, lookYaw * .25f, 0);
        p.set(RARM, .12f * s2 - .05f, 0, -.32f - .10f * s1);
        p.set(LARM, -.12f * s3 - .05f, 0, .32f + .10f * s2);
        p.set(RLEG, .16f + .14f * s3, 0, -.09f);
        p.set(LLEG, -.10f - .14f * s1, 0, .09f);
    }

    static void wave(Pose p, float t) {
        p.set(RARM, -.15f, 0, -2.55f + .38f * sin(t * 11f));
        p.set(HEAD, -.05f, -.12f, -.12f);
    }

    static void stretch(Pose p, float t) {
        p.set(RARM, -.2f, 0, -2.8f);
        p.set(LARM, -.2f, 0, 2.8f);
        p.set(HEAD, -.4f, 0, 0);
        p.set(BODY, -.15f, 0, 0);
        p.set(RLEG, .1f, 0, -.22f);
        p.set(LLEG, .1f, 0, .22f);
    }

    /** Süpermen uçuşu: kollar ileri, bacaklar geride (gövde yatırması kökte yapılır) */
    static void fly(Pose p, float t) {
        float s = sin(t * 14f) * .05f;
        p.set(HEAD, -.95f, 0, 0);
        p.set(BODY, 0, 0, 0);
        p.set(RARM, -3.0f + s, 0, -.08f);
        p.set(LARM, -2.6f - s, 0, .2f);
        p.set(RLEG, .12f + s, 0, -.05f);
        p.set(LLEG, .3f - s, 0, .05f);
    }

    static void crouch(Pose p) {
        p.set(HEAD, .25f, 0, 0);
        p.set(BODY, .45f, 0, 0);
        p.set(RARM, .9f, 0, -.25f);
        p.set(LARM, .9f, 0, .25f);
        p.set(RLEG, -.75f, 0, -.1f);
        p.set(LLEG, -.45f, 0, .1f);
    }

    static void stand(Pose p) {
        p.clear().set(RARM, 0, 0, -.04f).set(LARM, 0, 0, .04f);
    }

    private static float sin(float x) { return (float) Math.sin(x); }

    // {genişlik, yükseklik, derinlik, merkezX, merkezY, pivotX, pivotY, u, v, katman u, katman v, şişirme}
    private static float[] box(int part, boolean slim) {
        float aw = slim ? 3 : 4;
        return switch (part) {
            case HEAD -> new float[] { 8, 8, 8, 0, 28, 0, 24, 0, 0, 32, 0, .5f };
            case BODY -> new float[] { 8, 12, 4, 0, 18, 0, 12, 16, 16, 16, 32, .25f };
            case RARM -> new float[] { aw, 12, 4, -(4 + aw / 2), 18, -5, 22, 40, 16, 40, 32, .25f };
            case LARM -> new float[] { aw, 12, 4, 4 + aw / 2, 18, 5, 22, 32, 48, 48, 48, .25f };
            case RLEG -> new float[] { 4, 12, 4, -2, 6, -2, 12, 0, 16, 0, 32, .25f };
            default -> new float[] { 4, 12, 4, 2, 6, 2, 12, 16, 48, 0, 48, .25f };
        };
    }

    private static Matrix4f rotateAt(Matrix4f m, float px, float py, float[] a) {
        return m.translate(px * PX, py * PX, 0).rotateZ(a[2]).rotateY(a[1]).rotateX(a[0]).translate(-px * PX, -py * PX, 0);
    }

    /** Parçanın dünya matrisi: baş ve kollar gövdeye, bacaklar köke bağlı */
    private static Matrix4f partMatrix(Matrix4f root, Pose pose, int part, float[] b) {
        Matrix4f m = new Matrix4f(root);
        if (part == HEAD || part == RARM || part == LARM) rotateAt(m, 0, 12, pose.a[BODY]);
        return rotateAt(m, b[5], b[6], pose.a[part]);
    }

    /**
     * Kutunun yüzleri: her biri için sol üst, sol alt, sağ alt, sağ üst köşe (işaretler) ve skin dikdörtgeni.
     * Sıra: ön, arka, sağ (-x), sol (+x), üst, alt.
     */
    private static final int[][][] FACES = {
            { { -1, 1, 1 }, { -1, -1, 1 }, { 1, -1, 1 }, { 1, 1, 1 } },
            { { 1, 1, -1 }, { 1, -1, -1 }, { -1, -1, -1 }, { -1, 1, -1 } },
            { { -1, 1, -1 }, { -1, -1, -1 }, { -1, -1, 1 }, { -1, 1, 1 } },
            { { 1, 1, 1 }, { 1, -1, 1 }, { 1, -1, -1 }, { 1, 1, -1 } },
            { { -1, 1, -1 }, { -1, 1, 1 }, { 1, 1, 1 }, { 1, 1, -1 } },
            { { -1, -1, 1 }, { -1, -1, -1 }, { 1, -1, -1 }, { 1, -1, 1 } } };
    private static final float[] LIGHT = { 1.0f, .62f, .74f, .86f, 1.08f, .55f };

    private static float[] uvRect(int face, float u, float v, float w, float h, float d) {
        return switch (face) {
            case 0 -> new float[] { u + d, v + d, w, h };
            case 1 -> new float[] { u + d + w + d, v + d, w, h };
            case 2 -> new float[] { u, v + d, d, h };
            case 3 -> new float[] { u + d + w, v + d, d, h };
            case 4 -> new float[] { u + d, v, w, d };
            default -> new float[] { u + d + w, v, w, d };
        };
    }

    static void draw(Mesh mesh, Cam cam, Matrix4f root, Pose pose, boolean slim, int tint) {
        for (int part = 0; part < 6; part++) {
            float[] b = box(part, slim);
            Matrix4f m = partMatrix(root, pose, part, b);
            Vector3f center = m.transformPosition(new Vector3f(b[3] * PX, b[4] * PX, 0));
            mesh.object(cam.depthOf(center));
            for (int layer = 0; layer < 2; layer++) {
                float grow = layer == 0 ? 0 : b[11];
                float u = b[layer == 0 ? 7 : 9], v = b[layer == 0 ? 8 : 10];
                for (int f = 0; f < 6; f++) {
                    Vector3f[] c = new Vector3f[4];
                    for (int i = 0; i < 4; i++) {
                        int[] s = FACES[f][i];
                        c[i] = m.transformPosition(new Vector3f((b[3] + s[0] * (b[0] / 2 + grow)) * PX, (b[4] + s[1] * (b[1] / 2 + grow)) * PX, s[2] * (b[2] / 2 + grow) * PX));
                    }
                    float[] r = uvRect(f, u, v, b[0], b[1], b[2]);
                    mesh.face(c[0], c[1], c[2], c[3], Ease.shade(tint, LIGHT[f]), Mesh.SKIN, r[0] / 64f, r[1] / 64f, (r[0] + r[2]) / 64f, (r[1] + r[3]) / 64f);
                }
            }
        }
    }

    /** Skin pikseli başına bir nokta: modelin küplere dağılması ve küplerden toplanması için */
    static void texels(Matrix4f root, Pose pose, boolean slim, TexelSink sink) {
        for (int part = 0; part < 6; part++) {
            float[] b = box(part, slim);
            Matrix4f m = partMatrix(root, pose, part, b);
            int layers = part == HEAD ? 2 : 1;
            for (int layer = 0; layer < layers; layer++) {
                float grow = layer == 0 ? 0 : b[11];
                float u = b[layer == 0 ? 7 : 9], v = b[layer == 0 ? 8 : 10];
                for (int f = 0; f < 6; f++) {
                    float[] r = uvRect(f, u, v, b[0], b[1], b[2]);
                    int nx = (int) r[2], ny = (int) r[3];
                    for (int y = 0; y < ny; y++)
                        for (int x = 0; x < nx; x++) {
                            float fx = (x + .5f) / nx, fy = (y + .5f) / ny;
                            Vector3f p = new Vector3f();
                            for (int axis = 0; axis < 3; axis++) {
                                // köşe işaretlerinden çift doğrusal ara değer
                                float tl = FACES[f][0][axis], bl = FACES[f][1][axis], tr = FACES[f][3][axis];
                                float s = tl + (tr - tl) * fx + (bl - tl) * fy;
                                float half = (axis == 0 ? b[0] : axis == 1 ? b[1] : b[2]) / 2 + grow - .5f;
                                float val = (axis == 0 ? b[3] : axis == 1 ? b[4] : 0) + s * half;
                                p.setComponent(axis, val * PX);
                            }
                            sink.accept(m.transformPosition(p), (r[0] + x + .5f) / 64f, (r[1] + y + .5f) / 64f, LIGHT[f]);
                        }
                }
            }
        }
    }

    interface TexelSink {
        void accept(Vector3f pos, float u, float v, float light);
    }
}
