import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// Local diagnostic. This is deliberately NOT the production FaultQuill widget.
// Only GNOME Shell owns these actors; no native windows, global grabs or IPC.
const SIZE = 48;
const MARGIN = 4;
const GAP = 8;
const MENU_W = 208;
const MENU_H = 72;
const CHROME = {
    affectsInputRegion: true,
    affectsStruts: false,
    trackFullscreen: false,
};

export default class FaultQuillFullscreenProbe extends Extension {
    enable() {
        this._closeId = 0;
        this._signals = [];
        try {
            this._button = new St.Button({
                label: 'FQ',
                accessible_name: 'FaultQuill teste de tela cheia',
                reactive: true,
                can_focus: false,
                track_hover: true,
                style_class: 'fq-probe-button',
            });
            this._button.set_size(SIZE, SIZE);
            this._menu = new St.Button({
                label: 'Overlay GNOME OK',
                accessible_name: 'Fechar teste de menu',
                reactive: true,
                can_focus: false,
                track_hover: true,
                style_class: 'fq-probe-menu',
                visible: false,
            });
            this._menu.set_size(MENU_W, MENU_H);
            Main.layoutManager.addTopChrome(this._button, CHROME);
            this._buttonTracked = true;
            Main.layoutManager.addTopChrome(this._menu, CHROME);
            this._menuTracked = true;
            this._connect(this._button, 'enter-event', () => {
                this._cancelClose();
                if (this._available()) this._menu.show();
                return Clutter.EVENT_PROPAGATE;
            });
            this._connect(this._button, 'leave-event', () => {
                this._scheduleClose();
                return Clutter.EVENT_PROPAGATE;
            });
            this._connect(this._button, 'clicked', () => {
                this._cancelClose();
                if (this._available()) this._menu.show();
            });
            this._connect(this._menu, 'enter-event', () => {
                this._cancelClose();
                return Clutter.EVENT_PROPAGATE;
            });
            this._connect(this._menu, 'leave-event', () => {
                this._scheduleClose();
                return Clutter.EVENT_PROPAGATE;
            });
            this._connect(this._menu, 'clicked', () => this._menu.hide());
            this._connect(Main.layoutManager, 'monitors-changed', () => this._layout());
            this._connect(Main.sessionMode, 'updated', () => this._layout());
            this._connect(Main.overview, 'showing', () => this._hide());
            this._connect(Main.overview, 'hidden', () => this._layout());
            this._layout();
        } catch (error) {
            this.disable();
            throw error;
        }
    }

    _connect(object, signal, callback) {
        this._signals.push([object, object.connect(signal, callback)]);
    }

    _available() {
        return !!Main.layoutManager.primaryMonitor &&
            !Main.sessionMode.isLocked && !Main.overview.visible;
    }

    _layout() {
        if (!this._available()) {
            this._hide();
            return;
        }
        const monitor = Main.layoutManager.primaryMonitor;
        const x = monitor.x + monitor.width - SIZE - MARGIN;
        const y = monitor.y + Math.floor((monitor.height - SIZE) / 2);
        this._button.set_position(x, y);
        this._menu.set_position(
            x - GAP - MENU_W,
            monitor.y + Math.max(0, Math.floor((monitor.height - MENU_H) / 2))
        );
        this._button.show();
    }

    _cancelClose() {
        if (this._closeId) {
            GLib.Source.remove(this._closeId);
            this._closeId = 0;
        }
    }

    _scheduleClose() {
        this._cancelClose();
        this._closeId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
            this._closeId = 0;
            if (!this._button.hover && !this._menu.hover)
                this._menu.hide();
            return GLib.SOURCE_REMOVE;
        });
    }

    _hide() {
        this._cancelClose();
        this._button?.hide();
        this._menu?.hide();
    }

    disable() {
        this._hide();
        for (const [object, id] of this._signals ?? [])
            object.disconnect(id);
        this._signals = [];
        if (this._menuTracked) Main.layoutManager.removeChrome(this._menu);
        if (this._buttonTracked) Main.layoutManager.removeChrome(this._button);
        this._menuTracked = false;
        this._buttonTracked = false;
        this._menu?.destroy();
        this._button?.destroy();
        this._menu = null;
        this._button = null;
    }
}
