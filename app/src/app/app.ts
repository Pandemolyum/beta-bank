import { Component, inject } from '@angular/core';
import { BetaCore } from './core/beta-core';

@Component({
  selector: 'app-root',
  styleUrl: './app.scss',
  templateUrl: './app.html',
})
export class App {
  protected readonly core = inject(BetaCore).state;
}
