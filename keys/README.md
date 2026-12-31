# Ключи подписи релизов kOS

Здесь хранится только публичный ключ подписи релизов kOS.

- Файл: `keys/kos-release.asc` (ASCII-armored public key)
- Владелец: `kOS Release Signing Key <release@kos.local>`
- Отпечаток: `3843 B7A5 57B5 ED15 BF67  2545 B984 A975 5517 343C`
- Алгоритм: RSA 4096, только подпись (`sign`), срок действия 5 лет

## Проверка подписи

```bash
gpg --import keys/kos-release.asc
gpg --verify build/out/SHA256SUMS.asc build/out/SHA256SUMS
cd build/out && sha256sum -c SHA256SUMS
gpg --verify build/out/kOS-beta.iso.asc build/out/kOS-beta.iso
```

Ожидаемый отпечаток при `gpg --fingerprint release@kos.local`:

```
3843 B7A5 57B5 ED15 BF67  2545 B984 A975 5517 343C
```

## Приватный ключ

Приватный ключ в репозиторий не входит и не должен в него попадать.
Локально он лежит только в `build/out/kos-release-secret.asc` (каталог
`build/out` исключён из git правилом `/build/out/*` в `.gitignore`).
Домашний каталог GnuPG для подписи — `build/out/gnupg-home`.
Если ключ защищён паролем, он передаётся через переменную окружения
`KOS_GPG_PASSPHRASE` во время подписи; в командную строку и логи пароль
не пишется.

Подпись и проверка:

```bash
python build/sign-release.py
python build/sign-release.py --verify-only
```
