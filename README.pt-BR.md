<p align="center">
  <img src="assets/logo.png" alt="Logo do HuskyNext" width="120">
</p>

<h1 align="center">HuskyNext</h1>

<p align="center">
  Controle a iluminação do teclado <b>Husky Sled</b> no Linux com uma interface nativa em Rust e iced, sem o software oficial, que é exclusivo para Windows.
</p>

<p align="center">
  <a href="https://github.com/Leandro-74/HuskyNext-Rust">English</a> | <a href="README.pt-BR.md">Português</a>
</p>

<p align="center">
  <a href="https://github.com/Leandro-74/HuskyNext-Rust/actions/workflows/ci.yml"><img src="https://github.com/Leandro-74/HuskyNext-Rust/actions/workflows/ci.yml/badge.svg" alt="Status da CI"></a>
</p>

> ⚠️ Projeto não oficial. O protocolo foi obtido por engenharia reversa do tráfego USB HID. Ele não tem vínculo com a Husky. O protocolo pode variar entre modelos e revisões de firmware. Use por sua conta e risco.

## Sobre

HuskyNext é uma implementação independente e autocontida, em Rust, do controle de iluminação do teclado Husky Sled. Ela conversa diretamente com a interface HID vendor-specific e roda como um aplicativo desktop nativo em Wayland ou X11.

A interface é construída com iced. As configurações ficam em um pequeno arquivo JSON, e cada alteração é enviada ao teclado como um relatório de saída completo de 64 bytes.

## Recursos

- Controle a cor, o brilho, a velocidade e os 19 efeitos de iluminação.
- Escolha cores com um quadrado de saturação/brilho, uma barra de matiz, entrada HEX ou presets.
- Escolha o brilho e a velocidade entre os cinco níveis de cada um e veja o resultado em uma prévia animada do teclado. As animações aproximam cada efeito a partir do nome; os padrões exatos do firmware não são documentados.
- Aplique alterações automaticamente a até cerca de 8 envios por segundo.
- Envie a cor do seletor somente ao soltar o mouse.
- Salve a configuração após uma breve pausa nos ajustes.
- Detecte a interface de iluminação por Usage Page vendor-specific, com fallback pelo report descriptor do sysfs.
- Armazene em cache os dispositivos descobertos e redescubra apenas quando um path ficar obsoleto ou ao detectar novamente.
- Recupere a conexão após desconectar e reconectar o teclado, sem reiniciar o aplicativo.
- Identifique o dispositivo com uma luz roxa estática real (#8835E9) a 100%.
- Esqueça um dispositivo sem perder o estado de iluminação; o próximo dispositivo sobrescreve os campos antigos.
- Leia arquivos de configuração JSON antigos no formato plano e saneie valores inválidos antes de enviar.
- Grave a configuração de forma atômica, com permissões restritas ao usuário.
- Diagnostique o dispositivo pela linha de comando com `--list` e `--test`.
- Pisque um alerta no teclado pela linha de comando com `--notify`, para hooks e scripts de harnesses.
- Habilite ou desabilite os alertas de harnesses na página Notifications; o HuskyNext detecta cada harness, instala sua integração automaticamente e a remove ao desabilitar.
- Escolha a cor de cada alerta na página Notifications.
- Conceda acesso com uma regra udev que usa `TAG+="uaccess"` em vez de abrir o dispositivo para todos os usuários.

## Requisitos

- Linux com Wayland ou X11.
- Windows, para compilar e testar a partir do código-fonte, com uma toolchain Rust e um linker funcional (MSVC com o Visual Studio Build Tools, ou a toolchain GNU).
- Rust 1.88 ou superior.
- Teclado Husky Sled (controladora Sonix `0C45:8501` neste projeto).
- `pkg-config` ou `pkgconf`.
- Headers de desenvolvimento do libudev: `libudev-dev` no Debian e Ubuntu, `systemd-libs` no Arch Linux.

O `hidapi` é compilado com o backend `hidraw`. A biblioteca `hidapi` do sistema não é necessária, mas os headers do libudev são necessários no build.

## Instalação

```bash
git clone https://github.com/Leandro-74/HuskyNext-Rust.git
cd HuskyNext-Rust
cargo build --release
sudo install -Dm755 target/release/huskynext /usr/local/bin/huskynext
```

Para executar sem instalar, use `./target/release/huskynext`.

### Windows

Compile e teste a partir do código-fonte no PowerShell:

```powershell
cargo build --release
.\target\release\huskynext.exe --list
```

As etapas de regra udev, atalho e ícone abaixo são exclusivas do Linux. As verificações automatizadas rodam no Windows na CI; o controle de iluminação com hardware real no Windows não é coberto por testes automatizados.

### Regra udev

Sem uma regra udev, o acesso a `/dev/hidraw*` pode ser negado. Instale a regra do repositório:

```bash
sudo install -Dm644 packaging/99-huskynext.rules /etc/udev/rules.d/99-huskynext.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Reconecte o teclado depois de carregar a regra.

A regra usa os IDs Sonix `0c45:8501`. Ajuste os IDs se o seu teclado usar valores diferentes. `TAG+="uaccess"` concede acesso apenas ao usuário da sessão local ativa. Não use `MODE="0666"` em máquinas compartilhadas, porque isso permite que todo usuário local grave no dispositivo.

### Atalho no menu

```bash
install -Dm644 packaging/huskynext.desktop ~/.local/share/applications/huskynext.desktop
update-desktop-database ~/.local/share/applications
```

Para um atalho de sistema, instale o mesmo arquivo em `/usr/share/applications` com `sudo`. O atalho usa `Exec=huskynext`, então o binário precisa estar no `PATH`.

### Ícone

`assets/logo.png` é uma imagem de 512×512. Instale-a no diretório correspondente:

```bash
install -Dm644 assets/logo.png ~/.local/share/icons/hicolor/512x512/apps/huskynext.png
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor
```

Para um ícone de sistema, use `/usr/share/icons/hicolor/512x512/apps/huskynext.png` com `sudo` e atualize o cache nesse diretório. Se precisar de outro tamanho, redimensione a imagem antes de copiar.

## Uso

```bash
huskynext
```

O aplicativo abre com quatro páginas: **Lighting**, **Connection**, **Notifications** e **About**. A barra lateral mostra o estado atual da conexão.

### Primeira execução

1. Conecte o teclado.
2. Inicie o aplicativo. Se nenhum teclado estiver configurado, a página **Connection** abre primeiro.
3. Clique em **Detect again** se a lista estiver vazia.
4. Clique em **Test** em um dispositivo. O teclado deve ficar roxo (`#8835E9`) a 100%.
5. Clique em **Use this device** para salvar o vendor ID, o product ID, a interface e a Usage Page.
6. Ajuste a cor, o brilho, a velocidade ou o efeito na página **Lighting**, que abre quando você clica em **Use this device**.

A configuração fica em `~/.huskynext/config.json`. Para redefini-la, feche o aplicativo e remova esse arquivo. **Forget device** remove apenas o vínculo com o dispositivo e mantém as configurações de iluminação.

### Opções

- `huskynext`: abre a interface gráfica.
- `huskynext --list`: lista os dispositivos HID detectados com IDs, interface, Usage Page e path.
- `huskynext --hook HARNESS EVENT`: manipulador interno usado pelas integrações instaladas dos harnesses para tocar alertas e responder aos payloads dos hooks.
- `huskynext --notify KIND [--from HARNESS]`: pisca dois alertas breves para `complete`, `attention` ou `error` quando o efeito de iluminação é Static, alternando a cor configurada com a cor atual, e depois deixa o estado original restaurado. A origem opcional do harness é `opencode`, `antigravity`, `claude-code`, `codex` ou `cursor`.
- `huskynext --test [HEX]`: envia uma cor estática a 100% para o dispositivo salvo. A cor padrão é `8835E9`.
- `huskynext --version`: mostra a versão.
- `huskynext --help`: mostra o texto de ajuda.

`--test` usa o dispositivo salvo na configuração. Se o dispositivo salvo não for encontrado, o comando falha e não envia a cor para outro dispositivo. Sem dispositivo salvo, ele prefere a controladora Sonix ou Sled e depois o primeiro dispositivo vendor-specific. Uma cor inválida retorna o código de saída 2. Um aviso sobre arquivo de configuração inválido é impresso na saída de erro padrão.

`--notify KIND` pisca duas vezes rapidamente para `complete`, `attention` ou `error` e depois restaura a iluminação salva na configuração. Ele só envia mudanças de cor enquanto o efeito salvo é Static e mantém brilho e velocidade inalterados; em qualquer outro efeito o alerta é ignorado. Entre os piscas ele volta à cor atual em vez de apagar a iluminação. Ele usa a mesma regra de dispositivo salvo do `--test`. As integrações instaladas chamam `--hook HARNESS EVENT`, que segue as mesmas regras de alerta e usa o caminho absoluto do executável do HuskyNext. Se a interface gráfica estiver aberta e a iluminação mudar durante o alerta, o resultado da interface pode assumir depois que o alerta terminar. Alertas com uma fonte de harness (`--from HARNESS`, ou entradas `--hook` instaladas) só tocam quando as notificações estão habilitadas e esse harness está habilitado na página **Notifications**; um `--notify` simples, sem fonte, depende apenas do interruptor mestre.

As opções seguem esta prioridade: `--help`, `--version`, `--list`, `--hook`, `--notify`, `--test`.

## Notificações de harnesses

Abra a página **Notifications** e habilite um harness. O HuskyNext procura o diretório de configuração do harness (ou o executável dele no `PATH`), instala ou atualiza a integração automaticamente e registra a escolha. Desabilitar o harness remove apenas a integração do HuskyNext e preserva configurações não relacionadas do usuário. Ao iniciar, harnesses habilitados e detectados têm integrações ausentes restauradas automaticamente. Nenhum harness vem habilitado por padrão. Desligar **Keyboard alerts** nessa página silencia todos os alertas; um alerta com fonte de harness também exige que esse harness esteja habilitado, enquanto um `--notify` simples, sem `--from`, segue apenas o interruptor mestre.

- **OpenCode**: grava `~/.config/opencode/plugins/huskynext.ts`. Ele alerta na conclusão do turno, na falha de execução, em pedido de permissão e na criação de formulário.
- **Antigravity**: incorpora uma entrada `huskynext` em `~/.gemini/config/hooks.json`. Ele alerta em `ask_question`, em parada limpa e em término `ERROR`.
- **Claude Code**: incorpora hooks em `~/.claude/settings.json`. Ele alerta em notificações de permissão ou entrada, no fim do turno e na falha de parada.
- **Codex**: define `notify` em `~/.codex/config.toml`. Um valor `notify` existente é salvo em backup e restaurado ao desabilitar o harness. O Codex atualmente só reporta a conclusão do turno; o argumento JSON que ele anexa é ignorado.
- **Cursor**: incorpora hooks em `~/.cursor/hooks.json`. Ele alerta no fim do agente e na falha de uso de ferramenta.

Os exemplos em [`integrations/`](integrations/) refletem as entradas instaladas para configurações manuais; quando instalados manualmente, esperam `huskynext` no `PATH`. Configurações manuais também precisam habilitar o harness na página **Notifications**, ou o hook roda, mas o alerta é ignorado silenciosamente.

## Estrutura do projeto

```text
HuskyNext-Rust/
├── src/
│   ├── app.rs       # interface iced, estado do aplicativo e aplicação automática
│   ├── color.rs     # conversão entre HSV e RGB
│   ├── config.rs    # leitura e gravação de ~/.huskynext/config.json
│   ├── device.rs    # enumeração HID, descoberta, seleção e escrita
│   ├── integrations.rs  # detecção automática de harnesses, instalação e remoção
│   ├── lib.rs       # raiz da biblioteca
│   ├── main.rs      # entrada, linha de comando e diagnóstico
│   ├── notify.rs    # tipos de alerta e padrões de iluminação
│   └── protocol.rs  # efeitos, brilho, velocidade, cor e layout do relatório
├── assets/
│   └── logo.png
├── packaging/
│   ├── 99-huskynext.rules
│   └── huskynext.desktop
├── .github/workflows/ci.yml
├── docs/
│   ├── ARCHITECTURE.md  # mapa do código
│   ├── INDEX.md         # mapa da documentação
│   ├── PROTOCOL.md      # referência do protocolo HID
│   ├── STATE-READ-RESEARCH.md  # pesquisa sobre a leitura do estado
│   └── STATUS.md        # estado de verificação
├── integrations/     # modelos de integração de notificação para harnesses
├── Cargo.toml
├── Cargo.lock
├── CHANGELOG.md
├── LICENSE
├── README.md
└── README.pt-BR.md
```

## Como funciona

### Descoberta de dispositivos

O aplicativo enumera os dispositivos HID com `hidapi`. Um dispositivo é tratado como candidato de iluminação quando a Usage Page está no intervalo vendor-specific `0xFF00`–`0xFFFF`. No Linux, o aplicativo também lê os report descriptors em `/sys/class/hidraw/*/device/report_descriptor` e procura uma Usage Page vendor-specific no descritor.

Entradas duplicadas são agrupadas por path, interface e IDs. Dispositivos vendor-specific aparecem primeiro na lista.

Ao conectar, o aplicativo filtra os candidatos por vendor ID e product ID. A interface e a Usage Page salvas são usadas apenas quando ainda correspondem a um candidato. Isso mantém uma configuração antiga utilizável depois que uma atualização de firmware muda esses valores.

A lista de dispositivos fica em cache. Uma nova varredura ocorre apenas na inicialização, quando um path fica obsoleto ou quando o usuário clica em **Detect again**; a configuração manual procura apenas na lista em cache. Se um path em cache estiver obsoleto, o aplicativo redescobre os dispositivos uma vez e repete o envio. Erros de permissão não iniciam esse ciclo.

### Aplicação automática

Alterações marcam o estado como pendente. Um temporizador roda a cada 120 ms, o que dá cerca de 8 envios por segundo. O seletor de cor é a exceção: a cor é enviada ao soltar o mouse, não a cada movimento.

Depois da última alteração, a configuração é salva após uma pausa de cerca de 450 ms.

Se um envio automático falhar, a aplicação automática pausa e a interface mostra o erro. O estado final é enviado quando o usuário clica em **Try again** na linha de título da página **Lighting**, e esse envio salva o arquivo imediatamente. O estado de iluminação só é salvo depois de um envio bem-sucedido; as configurações de notificação são salvas imediatamente quando alteradas.

### Configuração

O arquivo `~/.huskynext/config.json` é um objeto JSON plano. O aplicativo lê arquivos com campos ausentes e valores antigos. Valores inválidos são saneados antes de qualquer envio: um efeito desconhecido vira **Static**, o brilho é limitado a 0–100% e a velocidade é limitada aos níveis 1–5.

Campos vazios são omitidos ao gravar. Uma configuração sem dispositivo, sem valores de iluminação e sem configurações de notificação é gravada como `{}`. O arquivo é gravado de forma atômica e recebe permissões `0600` no Linux.

**Forget device** limpa o vendor ID, o product ID, a interface e a Usage Page. O estado de iluminação é preservado. Um novo dispositivo sobrescreve os quatro campos de vínculo, mesmo quando a interface ou a Usage Page estão ausentes. Depois de **Forget device**, o arquivo contém apenas o estado de iluminação e as configurações de notificação, e a compatibilidade de ida e volta com ferramentas antigas não é garantida.

### Protocolo

A descrição completa está em [PROTOCOL.md](docs/PROTOCOL.md). Em resumo:

| Item | Valor |
| --- | --- |
| Tipo | HID output report (`SET_REPORT`) |
| Report ID | `0x04` |
| Tamanho | 64 bytes (ID mais 63 bytes de payload) |
| Efeito | offset `0x09`, `0x00`–`0x12` |
| Brilho | offset `0x0A`, `0x00`–`0x04` |
| Velocidade | offset `0x0B`, `0x04`–`0x00` (1=lenta, 5=rápida) |
| Cor | offsets `0x0E`, `0x0F` e `0x10` (R, G, B) |

Cada relatório carrega o estado completo. O teclado não oferece nenhuma forma conhecida de ler o estado: o relatório de entrada que ele devolve após cada envio apenas espelha o pacote enviado (veja [STATE-READ-RESEARCH.md](docs/STATE-READ-RESEARCH.md)).

## Qualidade

O workflow de integração contínua roda em cada push para a `main` e em pull requests. Ele roda em Ubuntu e Windows com Rust 1.88.0 e stable. O job do Linux instala o `libudev-dev`; ambos os jobs executam:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

Rode as mesmas verificações localmente antes de enviar alterações. A suíte de testes — testes da biblioteca e do binário, alguns só Unix — cobre a montagem do relatório, o parsing de cor, a sanitização e a gravação atômica da configuração, o parsing de report descriptors, a seleção de dispositivo com configurações antigas, a detecção de path obsoleto, a validação do relatório, o gating de notificações e os padrões de alerta, e a detecção, instalação e remoção de integrações de harnesses em homes temporários.

## Solução de problemas

- **Permissão negada ao abrir o dispositivo**: instale a regra udev de `packaging/99-huskynext.rules`, recarregue as regras e reconecte o teclado. A interface mostra a regra esperada com os IDs do dispositivo detectado para erros de permissão.
- **Teclado configurado não encontrado**: rode `huskynext --list`, verifique a conexão USB e clique em **Detect again**. `--test` falha nesse caso; ele não envia para outro dispositivo.
- **Aviso de configuração inválida**: o arquivo foi ignorado e os padrões foram usados. Corrija o JSON ou remova `~/.huskynext/config.json`.
- **O teclado continua roxo depois de um teste**: essa é a cor de identificação. Clique em **Use this device** e depois escolha a iluminação desejada.
- **O build falha por falta do libudev**: instale os headers de desenvolvimento. Use `libudev-dev` no Debian ou Ubuntu e `systemd-libs` no Arch Linux.
- **O ícone não aparece**: confirme o nome `huskynext.png` e o diretório `512x512` e atualize o cache de ícones.
- **Tamanho da janela no Wayland**: o compositor controla o tamanho e a posição iniciais. Mova ou redimensione a janela com as ferramentas do compositor.

## Contribuição

Encontrou um bug ou tem uma ideia? Abra uma [issue](https://github.com/Leandro-74/HuskyNext-Rust/issues) ou envie um pull request.

Mantenha os textos públicos em inglês e rode as verificações de qualidade antes de enviar uma alteração.

## Licença

Este projeto usa a licença MIT. Veja o arquivo [LICENSE](LICENSE) para detalhes.
