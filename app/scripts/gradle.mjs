// Runs Gradle in app/android on every system: `gradlew.bat` on Windows, and otherwise `gradlew`.
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const isWindows = process.platform === 'win32';
const result = spawnSync(isWindows ? '.\\gradlew.bat' : './gradlew', process.argv.slice(2), {
  cwd: join(import.meta.dirname, '..', 'android'),
  stdio: 'inherit',
  // Node can start a .bat file only through a shell.
  shell: isWindows,
});
if (result.error) console.error(`gradle: can't run it: ${result.error.message}`);
process.exit(result.status ?? 1);
