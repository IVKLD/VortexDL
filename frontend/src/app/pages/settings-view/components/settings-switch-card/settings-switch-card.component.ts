import { Component, inject, input } from "@angular/core";
import { MatSlideToggle } from "@angular/material/slide-toggle";
import { FieldTree, FormField } from "@angular/forms/signals";
import { SettingsState } from "../../settings.state";

@Component({
  selector: "app-settings-switch-card",
  imports: [MatSlideToggle, FormField],
  templateUrl: "./settings-switch-card.component.html",
  styleUrl: "./settings-switch-card.component.scss",
  host: {
    role: "button",
    tabindex: "0",
    "(click)": "toggle()",
    "(keydown.space)": "$event.preventDefault(); toggle()",
    "(keydown.enter)": "toggle()",
  },
})
export class SettingsSwitchCardComponent {
  private readonly _settingsState = inject(SettingsState);

  public readonly title = input.required<string>();
  public readonly description = input.required<string>();
  public readonly control = input.required<FieldTree<boolean>>();

  protected toggle(): void {
    const control = this.control()();
    control.controlValue.set(!control.controlValue());
    control.markAsDirty();

    this._settingsState.saveSettings();
  }

  protected onToggleChange(): void {
    this._settingsState.saveSettings();
  }
}
