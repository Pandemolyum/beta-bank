import { Component, inject } from '@angular/core';
import { RouterLink, RouterOutlet } from '@angular/router';
import { BetaCore } from './core/beta-core';
import { Downloads } from './core/downloads';

@Component({
  selector: 'app-root',
  imports: [RouterLink, RouterOutlet],
  styleUrl: './app.scss',
  templateUrl: './app.html',
})
export class App {
  protected readonly core = inject(BetaCore).state;
  protected readonly canDownload = inject(Downloads).isAvailable;
}
