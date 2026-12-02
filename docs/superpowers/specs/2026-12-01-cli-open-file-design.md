# Synapso — `synapso <arquivo|pasta>` pelo terminal, como o `zed` (Q125)

Design curto · 01/12/2026 · status: **aprovado pelo Weber em 01/12**, com as duas linhas **[proposta]**

## Intenção

Usar o Synapso pelo terminal como se usa o Zed: `synapso nota.md` devolve o terminal na hora e abre a
nota. Se o app já estiver aberto, a nota abre **na janela que já existe** (escolha do Weber: opção B).

## Como é hoje (lido em `public/main` 5163007; a `main` local estava 10 merges atrás)

- O binário é o app: roda em primeiro plano até a janela fechar, por isso o terminal fica preso.
- Não há instância única (nenhuma trava ou socket em `src/` e `crates/`): cada `synapso` abre outro
  processo. Duas janelas no mesmo vault, sem file watcher: o último a salvar ganha.
- `src/main.rs:52-65` trata qualquer argumento como pasta. Com um arquivo existente, dá erro
  "File exists". Com um caminho que não existe, como `x.txt`, cria uma PASTA `x.txt` e a grava como
  vault da próxima abertura (comportamento provado com `create_dir_all`).
- O índice só lista `.md` e `.canvas` (`src/index.rs:195-196`).

Relido em `public/dev` 1d48800 (base do branch): `open_vault` em `src/main.rs:498`, o flush em
`src/main.rs:499`, `App::open` em `src/app.rs:247`; o pin do Freya agora é `155724b4`, e lá
`focus_window` continua em `extensions.rs:212`.

## Comportamento proposto

| Comando | App fechado | App aberto |
|---|---|---|
| `synapso` | abre o app; terminal volta | traz a janela pra frente |
| `synapso nota.md` (existe, dentro do vault) | abre o app com a nota aberta | abre a nota na janela aberta, como `App::open` (`src/app.rs:237`) |
| `synapso ~/outro/nota.md` (existe, fora do vault) | a pasta do arquivo vira o vault, a nota abre | idem, pelo mesmo caminho do ⌘O (`open_vault`, `src/main.rs:493`) |
| `synapso pasta` | vira o vault (já é assim hoje) | vira o vault sem reabrir o app |
| `synapso novo.md` / `novo.canvas` (não existe) | **[proposta]** cria vazio e abre, como o Zed | idem |
| `synapso x.txt` (outra extensão, exista ou não) | erro no terminal: "só abre .md, .canvas ou pasta", exit 1, **nada criado** | idem |
| `synapso nome-sem-ponto` (não existe) | cria a pasta e vira o vault (como hoje) | idem |
| `synapso --foreground …` | **[proposta]** prende o terminal e mostra os logs (para depurar) | — |

Em todo caso, um caminho relativo é resolvido na pasta onde o comando foi digitado, antes de chegar ao
app (o app aberto tem outra pasta atual).

## Como (decidido)

- **Instância única.** O primeiro `synapso` procura um app já aberto. Se não achar, relança a si mesmo
  desligado do terminal (sem stdin, stdout e stderr; noutro grupo de processos) e sai. A cópia
  desligada vira a "dona" e escuta num canal local.
- O `synapso` seguinte acha a dona, manda os caminhos absolutos e sai com 0. A dona aplica a tabela
  acima e traz a janela pra frente. O Freya já tem `Platform::focus_window`
  (`freya-winit/src/extensions.rs:212` no rev `ab0e94ca`).
- Lançado pelo Finder ou pelo Dock (sem terminal), não relança nada: vira a dona direto.

## Restrições

- **Não perder texto.** Trocar de vault pelo terminal passa pelo mesmo `app.flush(...)` do ⌘O
  (`src/main.rs:494`): se salvar falhar, não troca.
- Só o mesmo usuário fala com o canal: socket Unix na pasta de config do usuário no mac e no linux.
- Se o socket sobrar de um app que crashou, o próximo `synapso` vira o dono (apaga e recria).
- Sem crate nova se der: `std::os::unix::net`; `async-channel` e `futures-channel` já estão no
  `Cargo.lock`, como dependências indiretas.
- O Windows continua funcionando. O build de release já não prende o `cmd` (`windows_subsystem`,
  `src/main.rs:6`); a instância única vale lá também.

## Fora do escopo

- Abrir `.txt` e outros formatos (o app é de notas `.md` e boards `.canvas`).
- Abrir pelo Finder ("Abrir com", duplo clique) e associar extensões no `Info.plist`.
- `--wait`, ou seja, esperar a nota fechar (o `zed --wait` faz isso).

## Abordagens

- **A. Cada `synapso` abre outra janela** (~2–3 h): recusada, porque aumenta o risco de duas janelas
  salvarem uma por cima da outra.
- **B. Instância única, como o Zed** (~1 dia, contando o Windows): **escolhida pelo Weber em 01/12**.
- **C. Só a função `syn` do zsh** (já aplicada em 01/12): devolve o terminal, mas não abre arquivo e só
  vale nesta máquina.

## Fica com quem constrói

- O formato da mensagem no canal (por exemplo, um caminho por linha).
- O transporte no Windows (named pipe, ou TCP em loopback com token num arquivo só do usuário).
- Como a mensagem chega ao estado do app: canal assíncrono acordando o loop do Freya, ou um timer
  curto. Se for timer, um comentário diz o teto e quando trocar.
- Duas execuções no mesmo instante, as duas sem dona: é raro e aceitável (abrem duas janelas).

## Aceite (o Weber testa no app instalado)

1. Com o app fechado, `synapso ~/Lab/agent/QUADRO-mac.md`: o terminal volta na hora e a nota abre.
2. Com o app aberto, `synapso <outra nota do vault>`: a nota abre como aba na MESMA janela, que vem
   pra frente; `ps` mostra um processo só.
3. `synapso /tmp/x.txt`: erro no terminal e nenhuma pasta `x.txt` criada.
4. Fechar o terminal não fecha o app.
5. Os gates da CI passam (lista copiada do workflow) e há testes para a tabela de casos, que é uma
   função pura do caminho e do vault.

## Onde

Mac (build nativo). Branch `feat/cli-open-file` a partir de `public/dev` (1d48800), PR em rascunho no
`webergnr/synapso`. ⚠ Mergear na `main` publica uma release (`release.yml`): só com OK do Weber.
