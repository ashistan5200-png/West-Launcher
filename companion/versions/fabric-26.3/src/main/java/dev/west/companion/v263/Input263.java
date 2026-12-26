package dev.west.companion.v263;

import com.mojang.blaze3d.platform.InputConstants;

/** 26.3 girdiyi SDL ile okur: tuş ve fare numaraları değişti. Ortak çekirdek eski (GLFW) numaraları bekler; çeviri yalnızca burada. */
final class Input263 {
    private Input263() {}

    /** SDL tuşu → çekirdeğin beklediği numara; çekirdeğin kullanmadığı tuşlar -1 */
    static int key(int sdl) {
        return switch (sdl) {
            case InputConstants.KEY_ESCAPE -> 256;
            case InputConstants.KEY_RETURN -> 257;
            case InputConstants.KEY_TAB -> 258;
            case InputConstants.KEY_BACKSPACE -> 259;
            case InputConstants.KEY_INSERT -> 260;
            case InputConstants.KEY_DELETE -> 261;
            case InputConstants.KEY_RIGHT -> 262;
            case InputConstants.KEY_LEFT -> 263;
            case InputConstants.KEY_DOWN -> 264;
            case InputConstants.KEY_UP -> 265;
            case InputConstants.KEY_NUMPADENTER -> 335;
            default -> -1;
        };
    }

    /** SDL: 1 sol, 2 orta, 3 sağ → çekirdek: 0 sol, 1 sağ, 2 orta */
    static int button(int sdl) {
        return switch (sdl) {
            case InputConstants.MOUSE_BUTTON_LEFT -> 0;
            case InputConstants.MOUSE_BUTTON_RIGHT -> 1;
            case InputConstants.MOUSE_BUTTON_MIDDLE -> 2;
            default -> sdl - 1;
        };
    }
}
