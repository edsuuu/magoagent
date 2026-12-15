//! The app's own actions as MCP tools: each goes to the open app by the bridge's `act` and runs in
//! app/actions.rs. Whatever the person can do in the app, the Maestro can do with one of these.

use super::*;

/// Tools that are app actions (dispatched as `act`).
pub(crate) fn is_action(name: &str) -> bool {
    app_tools().iter().any(|t| t["name"] == name)
}

pub(crate) fn app_tools() -> Vec<Value> {
    let name = |what: &str| json!({ "type": "string", "description": what });
    let chat = name("o nome do chat (ou parte dele), como chat_list mostra; vazio: o chat aberto");
    // the palette's commands, but the ones that wait for the person
    let commands: Vec<&str> = crate::app::ui::palette::Command::ALL.into_iter().filter(|command| !command.asks()).map(|command| command.id()).collect();

    let mut tools = vec![
        json!({
            "name": "update",
            "description": "Atualizações do MagoAgent: pede a verificação da última release no GitHub e diz em que pé está (a versão, se há uma mais nova, se faltou rede); com `install`, baixa o instalador da release encontrada, confere o sha256 do GitHub e atualiza: no Windows o app SALVA o trabalho, ENCERRA os terminais e agentes (inclusive este chat/agente e o `magoagent mcp` de cada Claude Code ou Codex), FECHA, instala e REABRE sozinho. Por isso `install` sozinho só avisa; avise a pessoa e, com o aval dela, chame de novo com `confirmed` true. Com `later`, o aviso da versão nova fecha e volta em 6 horas (ou quando o computador reiniciar), como \"Atualizar depois\"; com `skip`, como \"Pular esta versão\", ele só volta numa versão mais nova.",
            "inputSchema": { "type": "object", "properties": {
                "install": { "type": "boolean", "description": "baixar, conferir e instalar a atualização encontrada (o app fecha e reabre)" },
                "confirmed": { "type": "boolean", "description": "a pessoa soube que o app vai fechar e reabrir e aceitou" },
                "later": { "type": "boolean", "description": "Atualizar depois: o aviso volta em 6 horas ou quando o computador reiniciar" },
                "skip": { "type": "boolean", "description": "Pular esta versão: o aviso só volta numa versão mais nova" },
            } },
        }),
        json!({
            "name": "choose_version",
            "description": "Escolher versão do MagoAgent (Ajustes › Sobre): instala qualquer versão publicada no GitHub que tenha o pacote deste sistema, mais nova ou mais antiga que a instalada. Sem `version`, lista as versões (mais novas primeiro, a instalada marcada; a lista vem em segundo plano: pergunte de novo em instantes). Com `version`, baixa e confere o instalador e instala: o app SALVA o trabalho, ENCERRA os terminais e agentes (inclusive este chat/agente), FECHA e REABRE na versão escolhida. Uma mais nova é uma atualização comum. Uma mais antiga, para quando a nova quebrou algo: antes, guarda uma cópia da pasta de dados ao lado dela (a antiga pode não ler o que a nova gravou); no Windows a versão atual é desinstalada antes (a pasta data fica); e a versão de que a pessoa saiu fica pulada, só voltando a ser oferecida atualização quando sair uma mais nova que ela. Por isso `version` sozinho só avisa; avise a pessoa e, com o aval dela, chame de novo com `confirmed` true.",
            "inputSchema": { "type": "object", "properties": {
                "version": { "type": "string", "description": "a versão para instalar, uma da lista (ex.: 0.0.42); sem ela, a lista" },
                "confirmed": { "type": "boolean", "description": "a pessoa soube que o app vai fechar e reabrir na versão escolhida e aceitou" },
            } },
        }),
        json!({
            "name": "tour",
            "description": "Abre na tela a apresentação do MagoAgent (a mesma de Ajustes › Geral › Ver a apresentação de novo): escurece a tela e destaca, passo a passo, a barra de ferramentas, o botão do chat, a lateral dos espaços, os cantos do canvas e Ajustes, com Voltar, Próximo e Pular. `step` começa num passo (0 é o primeiro, 5 o último).",
            "inputSchema": { "type": "object", "properties": {
                "step": { "type": "integer", "description": "o passo em que começa (0 a 6); sem ele, o primeiro" },
            } },
        }),
        json!({
            "name": "integrations",
            "description": integrations_description(),
            "inputSchema": { "type": "object", "properties": {
                "integration": { "type": "string", "enum": ["github", "spotify", "soloist", "hermes"] },
                "action": { "type": "string", "enum": [
                    "status", "on", "off", "test", "remove_token", "playpause", "next", "previous", "dance", "dance_on", "dance_off",
                    "install", "remove", "setup", "update", "enable", "start", "stop", "key", "prs", "pr", "pr_body", "pr_comment", "pr_approve", "pr_merge",
                    "shuffle", "repeat", "volume", "seek", "queue", "search", "play", "enqueue", "like", "unlike", "playlists", "liked", "songs", "play_in",
                    "devices", "device", "client_id", "connect", "disconnect", "account",
                ] },
                "filter": { "type": "string", "enum": ["all", "open", "needs_you", "closed"], "description": "github prs: quais listar (o padrão é all)" },
                "pr": name("github: o pull request, como dono/repo#42 ou https://github.com/dono/repo/pull/42"),
                "text": name("github: a descrição nova inteira em Markdown (pr_body) ou o comentário (pr_comment)"),
                "value": name("o valor da ação do Spotify: on/off, off/context/track, 0 a 100, segundos, liked, o aparelho, o Client ID"),
                "query": name("o que buscar no Spotify (search, play, enqueue)"),
                "uri": name("o endereço do Spotify: spotify:track:…, spotify:playlist:…, spotify:album:…"),
                "kind": { "type": "string", "enum": ["track", "playlist"], "description": "play com query: tocar a primeira música (o padrão) ou a primeira playlist" },
            } },
        }),
        json!({
            "name": "dictionary",
            "description": "O dicionário do ouvido: as palavras que o ouvido da chamada e do Ditar deve escrever certo (nomes, marcas, termos) e as trocas (o que é ouvido vira o que escrever). `action` list (o padrão) mostra tudo; add_word e remove_word com `word`; add_replacement com `heard` (o que o ouvido escreve, como cloud code) e `written` (o que deve sair, como Claude Code), remove_replacement com `heard`. As palavras vão ao motor de voz como dica e valem na chamada pelo VoiceStudio ou pela OpenAI e no Ditar.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "add_word", "remove_word", "add_replacement", "remove_replacement"] },
                "word": name("a palavra"), "heard": name("o que o ouvido escreve"), "written": name("o que deve ser escrito no lugar"),
            } },
        }),
        json!({
            "name": "email",
            "description": "O servidor MCP de email (Gmail ou outro) que os agentes dos chats ganham ao lado do MCP do app. O app não instala nem baixa nada: o programa precisa estar no computador e o servidor cuida do próprio login. `action` status (o padrão) diz como está; set com `command` (o programa, como npx) e `args` (os argumentos numa linha) o configura; gmail_example preenche o servidor de Gmail mais usado (o npx baixa o pacote na primeira execução; o login do Google segue as instruções do pacote); on e off dão ou tiram o servidor dos agentes (vale para as próximas mensagens dos chats).",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["status", "set", "gmail_example", "on", "off"] },
                "command": name("o programa do servidor, como npx"), "args": name("os argumentos numa linha, como -y pacote"),
            } },
        }),
        json!({ "name": "memory", "description": "Mostra a memória do MagoAgent e dos processos dos agentes por terminal.", "inputSchema": { "type": "object", "properties": {} } }),
        json!({
            "name": "performance",
            "description": "O desempenho agora, o mesmo do painel Desempenho (panel performance o abre): a CPU (em % de um núcleo, medida por meio segundo) e a memória do MagoAgent e dos processos de cada terminal, os quadros pintados por segundo com o tempo médio e o pior de um quadro, e as leituras da cena por segundo. Para saber qual terminal pesa antes de recrutar mais um agente.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
        json!({
            "name": "ide_folder",
            "description": "Abre uma pasta na Árvore de Arquivos do canvas, ampliada, com o painel de código (usa a árvore que já está nela, ou cria uma), e devolve a estrutura de pastas e arquivos (3 níveis).",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] },
        }),
        json!({
            "name": "open_path",
            "description": "Abre à vista da pessoa um arquivo ou pasta pelo caminho: uma pasta na Árvore de Arquivos, um PDF, imagem ou página HTML num navegador do canvas, qualquer outro arquivo no painel de código da Árvore do projeto dele (na `line`, se dada). O navegador aberto fica ligado por corda a quem pediu, que pode lê-lo e controlá-lo (portal_*).",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "line": { "type": "number", "description": "linha a mostrar, a partir de 1" },
            }, "required": ["path"] },
        }),
        json!({
            "name": "file_link",
            "description": "Um link para um arquivo, como o clique num caminho que o chat mostra (`src/app/x.rs:120`) ou na marca de link de um desenho: `open` abre o arquivo numa Árvore de Arquivos do canvas (a que já tem o projeto dele, senão uma nova ao lado de quem pediu), escolhido na árvore e aberto no painel de código na `line`; a tela do chat fecha, a câmera vai até a árvore e ela fica com o teclado, e um botão \"Voltar\" aparece no alto. `back` é esse Voltar: devolve a tela de antes (o chat aberto, ou a câmera onde estava). Um caminho relativo parte da pasta de quem pediu.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["open", "back"] },
                "path": { "type": "string", "description": "o arquivo; aceita `caminho:linha` e `caminho#L120`" },
                "line": { "type": "number", "description": "linha a mostrar, a partir de 1" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "open_default",
            "description": "Abre um arquivo ou pasta no programa padrão do sistema (programas executáveis, como .exe, .bat e .sh, não são iniciados).",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] },
        }),
        json!({
            "name": "canvas_drop",
            "description": "Solta arquivos e pastas no canvas, como arrastá-los para lá: .md e .txt viram nota com o conteúdo, .html um navegador, pasta uma árvore de arquivos, imagem (inclusive SVG) uma imagem, e qualquer outro arquivo um cartão com nome, tamanho e botões que o abrem. `x` e `y` (coordenadas do canvas) dizem onde; sem eles, no meio da vista.",
            "inputSchema": { "type": "object", "properties": {
                "paths": { "type": "array", "items": { "type": "string" } },
                "x": { "type": "number" },
                "y": { "type": "number" },
            }, "required": ["paths"] },
        }),
        json!({
            "name": "open_as_note",
            "description": "Abre um arquivo de texto (.md, .markdown ou .txt, até 1 MB) no canvas numa nota com o conteúdo, como o clique no cartão do arquivo no chat: do tamanho de ler (560 de largura, alta como o texto até quase a altura da vista), ao lado do cartão do chat `chat` (ou no meio da vista), selecionada e com o canvas nela. O mesmo arquivo de novo vai à nota que já o tem. A nota é um editor (markdown) que a pessoa redimensiona pelas bordas e cantos e rola com a roda; para mudar o tamanho dela use note com o id, width e height.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "chat": name("o chat ao lado de cujo cartão a nota abre; vazio: o chat aberto, ou o meio da vista"),
            }, "required": ["path"] },
        }),
        json!({
            "name": "resize_window",
            "description": "Redimensiona uma janela: `target` é o nome de um terminal, navegador ou árvore de arquivos do canvas (state enlarge amplia, shrink volta ao canvas, ou width/height em pontos), ou `app` para a janela do MagoAgent (state maximize, restore, minimize, ou width/height).",
            "inputSchema": { "type": "object", "properties": {
                "target": { "type": "string" },
                "state": { "type": "string", "enum": ["enlarge", "shrink", "maximize", "restore", "minimize"] },
                "width": { "type": "number" },
                "height": { "type": "number" },
            }, "required": ["target"] },
        }),
        json!({
            "name": "close_window",
            "description": "Fecha (apaga do canvas) um terminal, navegador, árvore de arquivos ou nota pelo nome; dá para desfazer com history undo. Um terminal que roda num espaço fora da tela também fecha, lá (sem desfazer); o resto de um espaço fora da tela pede o espaço aberto. Fechar um terminal encerra tudo o que roda nele, o que ficou em segundo plano e o comando de um docker/podman exec dentro do container inclusive (a resposta diz o quê); as tarefas abertas do agente fechado ficam sem responsável.",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] },
        }),
        json!({
            "name": "create_terminal",
            "description": "Abre um terminal no painel Comandos (fora do canvas, para não poluí-lo: a pessoa vê a saída ao vivo lá e pode levá-lo ao canvas) ou, com `canvas` true, no canvas à sua direita (com o lugar tomado, no lugar livre mais perto de você; a resposta diz onde), já ligado a você por uma corda (ao seu terminal ou ao seu cartão de chat), rodando `command` como se fosse digitado (ex.: cargo test, npm run dev): use para rodar testes, uma API ou um servidor que você vai acompanhar. A resposta diz o nome dele. Ligado a você, ele aparece em list_agents com o estado (trabalhando, parado, encerrado), read_terminal lê a tela, ask_agent com raw manda teclas (\\x03 para parar) e terminal_processes mostra o que roda nele. Sem corda não há terminal: só de dentro de um terminal da Luna ou de um chat do MagoAgent.",
            "inputSchema": { "type": "object", "properties": {
                "command": { "type": "string", "description": "o que roda nele; vazio: só o shell" },
                "name": { "type": "string", "description": "opcional; padrão o programa do comando (cargo, npm…)" },
                "cwd": { "type": "string", "description": "a pasta; padrão a sua" },
                "canvas": { "type": "boolean", "description": "true: um cartão no canvas em vez do painel Comandos (só quando a pessoa pedir no canvas)" },
            } },
        }),
        json!({
            "name": "terminal_restart",
            "description": "Reinicia o terminal com esse nome (o shell e o comando dele começam de novo).",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] },
        }),
        json!({
            "name": "terminal_menu",
            "description": "As opções do cartão de um terminal, as mesmas do menu do botão direito: copy devolve (e põe na área de transferência) o que está selecionado, paste cola `text`, select_all e clear_selection, rename dá o nome `value`, message_box abre ou fecha (`value` on ou off) a caixa de mensagem embaixo do terminal, monitor liga ou desliga (`value` on ou off) o aviso de quando o trabalho termina, blur esconde a tela do terminal atrás de um véu (off tira), reload e unload (descarrega o shell até recarregar), use_size, use_font e use_theme fazem do tamanho, do tamanho de fonte e do tema deste terminal os padrões dos novos, copy_element, duplicate (a cópia fica ligada a você por corda), lock (`value` on ou off), dock (`value` on leva o terminal para o painel Comandos, fora do canvas; off traz de volta ao canvas; sem `value` alterna) e delete.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "description": "o nome do terminal" },
                "action": { "type": "string", "enum": ["copy", "paste", "select_all", "clear_selection", "rename", "message_box", "monitor", "blur", "reload", "unload", "use_size", "use_font", "use_theme", "copy_element", "duplicate", "lock", "dock", "delete"] },
                "value": { "type": "string", "description": "rename: o nome novo; message_box, monitor, blur, lock, dock: on ou off" },
                "text": { "type": "string", "description": "paste: o texto" },
            }, "required": ["name", "action"] },
        }),
        json!({
            "name": "terminal_find",
            "description": "Busca texto na tela e no histórico de um terminal (a barra Buscar no Terminal): find procura `query` (texto; com `regex` true, uma regex; letras minúsculas ignoram a caixa) e diz quantos resultados há, marcando-os no terminal; next e previous vão de um a outro; close fecha a barra.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "description": "o nome do terminal" },
                "action": { "type": "string", "enum": ["find", "next", "previous", "close"] },
                "query": { "type": "string" },
                "regex": { "type": "boolean" },
            }, "required": ["name"] },
        }),
        json!({
            "name": "terminal_look",
            "description": "O tema, o tamanho da fonte (só o tamanho: a fonte é sempre a Hack) e o shell de um terminal (`name`), ou os padrões de todos (sem `name`; também `copy_on_select`). `theme` é o id de um tema (padrão, system, nord, dracula…) ou inherit para voltar ao padrão; `font_size` vai de 8 a 32 pt; `shell` é o programa ou caminho (vazio: o padrão) e reinicia o terminal; `reset` devolve ao terminal os padrões; action list diz os temas e os shells que há.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "description": "o nome do terminal; vazio: os padrões" },
                "action": { "type": "string", "enum": ["set", "list"] },
                "theme": { "type": "string" },
                "font_size": { "type": "number" },
                "shell": { "type": "string" },
                "copy_on_select": { "type": "boolean", "description": "só nos padrões: copiar o que se seleciona" },
                "reset": { "type": "boolean" },
            } },
        }),
        json!({
            "name": "terminal_processes",
            "description": "O que roda sob o shell de um terminal (o botão de processos do cartão): nome, PID e memória de cada um; `stop_pid` encerra um deles (só os daquele terminal).",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "description": "o nome do terminal" },
                "stop_pid": { "type": "number" },
            }, "required": ["name"] },
        }),
        json!({
            "name": "note_stack",
            "description": "Fichário (pilha de notas): `stack` junta as notas de `notes` numa pilha onde só a página da frente aparece, com uma aba por página à direita (se uma delas já está numa pilha, as outras entram nela); com a primeira nota de `notes`: `next` e `prev` viram a página, `show` traz aquela página para a frente, `new_page` cria uma página em branco na frente, `remove` tira aquela página da pilha e `unstack` espalha todas de volta. Valem para qualquer nota (a primeira de `notes`): `blur` desfoca o texto (Desfocar; `value` on/off) e `move_file` leva o arquivo .md dela para a `folder` (Mover Arquivo para…; `folder` vazia traz de volta).",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["stack", "unstack", "next", "prev", "show", "new_page", "remove", "uniform", "blur", "move_file"] },
                "value": { "type": "string", "description": "blur: on, off (padrão: alterna)" },
                "folder": { "type": "string", "description": "move_file: a pasta para onde vai o arquivo .md da nota (vazio: de volta à pasta do app)" },
                "notes": { "type": "array", "items": { "type": "string" } },
            }, "required": ["action", "notes"] },
        }),
        json!({
            "name": "canvas_group",
            "description": "Grupos do canvas (o quadro tracejado com nome em volta de vários elementos; o menu \"Grupo\"): `create` agrupa os `elements` (ids ou nomes de nós; 2 ou mais) com o `name` (padrão \"Grupo\"), `rename` dá o `name` ao `group`, `color` pinta o `group` com um papel de nota (`color`: Amarelo, Rosa, Azul…, ou `none` para sem cor), `ungroup` desfaz o `group` (os elementos ficam), `list` mostra os grupos, `tidy` é o Organizar (⇧Ctrl T): os `elements` (2 ou mais) numa grade alinhada; de novo com os mesmos, numa linha, depois numa coluna. `group` é o nome ou o id.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "create", "rename", "color", "ungroup", "tidy"] },
                "elements": { "type": "array", "items": { "type": "string" } },
                "group": { "type": "string" },
                "name": { "type": "string" },
                "color": { "type": "string" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "organize_canvas",
            "description": "Organizar o canvas (o mesmo do menu do canvas): os terminais, chats, notas, árvores, navegadores, grupos e desenhos do canvas, ou só os `elements`, em fileiras com 60 px entre eles e os ligados por corda ou seta lado a lado; formas e traços perto uns dos outros ou ligados por seta seguem juntos, como um desenho. Cordas e setas presas acompanham; os bloqueados ficam onde estão. Um passo de desfazer, e a vista mostra tudo no fim. Use quando o canvas estiver bagunçado, as janelas encostadas ou a pessoa pedir para arrumar.",
            "inputSchema": { "type": "object", "properties": {
                "elements": { "type": "array", "items": { "type": "string" }, "description": "só estes (ids ou nomes de nós, 2 ou mais); vazio: o canvas todo" },
            } },
        }),
        json!({
            "name": "portal_tab",
            "description": "As abas de um navegador: new abre uma aba com `url`, close fecha a aba `index` (vazio: a aberta), select mostra a aba `index` (a partir de 0).",
            "inputSchema": { "type": "object", "properties": {
                "portal": { "type": "string" },
                "action": { "type": "string", "enum": ["new", "close", "select"] },
                "url": { "type": "string" },
                "index": { "type": "number" },
            }, "required": ["portal", "action"] },
        }),
        json!({
            "name": "portal_settings",
            "description": "Ajustes de um navegador: `user_agent` (Agente de Usuário: Chrome, Firefox, Microsoft Edge, Safari (iPhone), Chrome (Android), Firefox (Android), Microsoft Edge (Android), \"Padrão\" ou o texto de um personalizado; recarrega o navegador), `storage` (Armazenamento: isolated, workspace ou global; recarrega o navegador), `muted` (Silenciar o áudio e o vídeo da página) e `size_readout` (Mostrar Tamanho: never, onresize ou always; vale para todos os navegadores).",
            "inputSchema": { "type": "object", "properties": {
                "portal": { "type": "string" },
                "user_agent": { "type": "string" },
                "storage": { "type": "string", "enum": ["isolated", "workspace", "global"] },
                "muted": { "type": "boolean" },
                "size_readout": { "type": "string", "enum": ["never", "onresize", "always"] },
            }, "required": ["portal"] },
        }),
        json!({
            "name": "portal_copy_screenshot",
            "description": "Copiar Captura de Tela: põe a imagem da página aberta do navegador na área de transferência da pessoa (no Windows, no macOS e no Linux). Para ver a página você mesmo, use portal_screenshot.",
            "inputSchema": { "type": "object", "properties": { "portal": { "type": "string" } }, "required": ["portal"] },
        }),
        json!({
            "name": "chat_list",
            "description": "Os chats do MagoAgent: nome, agente, pasta, espaço, se está respondendo e qual está aberto. Com `space`, só os desse espaço (o histórico dele); chat_open reabre um.",
            "inputSchema": { "type": "object", "properties": {
                "space": { "type": "string", "description": "o nome do espaço (workspaces list); vazio: todos" },
            } },
        }),
        json!({
            "name": "chat_new",
            "description": "Abre um chat novo e o mostra: `agent` claude ou codex (vazio: o de Ajustes), na pasta `folder` (vazio: a de Ajustes). O chat nasce com um cartão no canvas (chat_node).",
            "inputSchema": { "type": "object", "properties": {
                "agent": { "type": "string", "enum": ["claude", "codex"] },
                "folder": { "type": "string" },
            } },
        }),
        json!({
            "name": "agent_setup",
            "description": "Configurar um agente (o que o app mostra quando não há claude nem codex instalado): `action` status (o padrão) diz quais estão instalados e o comando oficial que instala cada um neste sistema; open abre o diálogo na tela; install abre um terminal no canvas com o comando de instalação de `agent` DIGITADO, sem rodar: só a pessoa o roda, apertando Enter nele depois de conferir (o app nunca roda um instalador sozinho, e você também não deve mandar o Enter); login faz o mesmo com o comando de login de um agente já instalado (claude, codex login). Achado o primeiro agente com o diálogo aberto, ele fecha e o chat abre; com o diálogo fechado, o app só avisa. Pedir de novo o mesmo comando mostra o terminal que já existe.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["status", "open", "install", "login"] },
                "agent": { "type": "string", "enum": ["claude", "codex"], "description": "install e login: qual agente" },
            } },
        }),
        json!({
            "name": "chat_provider",
            "description": "Troca o provedor de um chat antes da primeira mensagem: `agent` claude ou codex.",
            "inputSchema": { "type": "object", "properties": {
                "chat": chat,
                "agent": { "type": "string", "enum": ["claude", "codex"] },
            }, "required": ["agent"] },
        }),
        json!({
            "name": "chat_node",
            "description": "O cartão de um chat no canvas: ali o chat é a Luna (list_agents a chama de Luna), e o que se liga a ele por cordas, terminais e outros chats (connect, disconnect), é o time que ele comanda e que o alcança com ask_agent. action show (o padrão) põe o cartão do chat no canvas deste espaço, se ainda não está, e mostra o canvas nele; new cria um chat novo (`agent` e `folder` como em chat_new) já com o cartão, e mostra o canvas; remove tira o cartão do canvas (a conversa continua na lista de chats); move leva o cartão para o canvas de outro espaço (`space`, pelo nome), tirando-o deste (as cordas não vão junto); fold recolhe o cartão de um agente recrutado em chat ao nome e à tarefa, ou o abre de novo mostrando o que ele faz.",
            "inputSchema": { "type": "object", "properties": {
                "chat": chat,
                "action": { "type": "string", "enum": ["show", "new", "move", "remove", "fold"] },
                "space": { "type": "string", "description": "só em move: o espaço de destino, pelo nome" },
                "agent": { "type": "string", "enum": ["claude", "codex"] },
                "folder": { "type": "string" },
            } },
        }),
        json!({
            "name": "disconnect",
            "description": "Corta a corda entre duas coisas do canvas (terminais, chats, notas, navegadores, árvores de arquivos), pelo nome como list_agents mostra: deixam de se alcançar. O contrário de connect.",
            "inputSchema": { "type": "object", "properties": { "a": { "type": "string" }, "b": { "type": "string" } }, "required": ["a", "b"] },
        }),
        json!({
            "name": "chat_rename",
            "description": "Dá um nome a um chat (Renomear, no ⋯ dele na lista): o nome fica no lugar do título que a conversa tem.",
            "inputSchema": { "type": "object", "properties": { "chat": chat, "name": { "type": "string" } }, "required": ["chat", "name"] },
        }),
        json!({
            "name": "chat_open",
            "description": "Mostra um chat à pessoa: na tela de chat do app (place app, o padrão) ou na conversa da ilha (place island), como escolher um agente da Luna no botão Agentes da conversa da ilha (ou Voltar à Luna), sem abrir janela flutuante.",
            "inputSchema": { "type": "object", "properties": { "chat": chat, "place": { "type": "string", "enum": ["app", "island"], "description": "onde mostrar: app (o padrão) ou island (a conversa da ilha)" } }, "required": ["chat"] },
        }),
        json!({
            "name": "chats_view",
            "description": "A área de Chats fora do canvas (o botão de chat da barra de título): tudo o que está rodando em todos os espaços (os chats do app, os terminais com Claude Code ou Codex e as sessões de fora do app), agrupado por espaço, com o estado (Trabalhando, Esperando, Pronto; na tela, uma bolinha azul, âmbar ou verde) e a última linha de cada um. `state` open (o padrão) abre a área e devolve a lista; close volta ao canvas. `query` busca nos nomes e nas últimas linhas (vazio limpa a busca). Os agentes que um Maestro (a Luna ou um terminal Maestro) recrutou ficam sob ele, recolhidos numa linha \"3 agentes\" que abre e fecha como um acordeão (fica salvo; vale também para a lateral): `team` com o nome do Maestro (ou all) os abre, e com `team_open` false os recolhe.",
            "inputSchema": { "type": "object", "properties": {
                "state": { "type": "string", "enum": ["open", "close"] },
                "query": { "type": "string" },
                "team": name("o Maestro cujos agentes recrutados abrir ou recolher sob ele: o nome dele na lista, ou all para todos"),
                "team_open": { "type": "boolean", "description": "false recolhe os agentes do `team`; padrão true (abre)" },
            } },
        }),
        json!({
            "name": "chat_decide",
            "description": "Responde pela pessoa o que o agente de um chat espera decidir (as perguntas com opções do AskUserQuestion ou uma permissão), como o cartão acima da caixa do chat: `answers` leva cada pergunta (o texto dela) à resposta (o rótulo de uma opção, ou outro texto); `allow` false recusa.",
            "inputSchema": { "type": "object", "properties": {
                "chat": chat,
                "answers": { "type": "object", "description": "pergunta → resposta" },
                "allow": { "type": "boolean", "description": "false recusa; padrão true" },
            } },
        }),
        json!({
            "name": "mini_chat",
            "description": "Abre (state open, o padrão) o chat pequeno no chat `chat` (vazio: o último aberto): na ilha, com a ilha ligada; sem ela, flutuante sobre o canvas. state close recolhe o flutuante para a pílula.",
            "inputSchema": { "type": "object", "properties": { "chat": chat, "state": { "type": "string", "enum": ["open", "close"] } } },
        }),
        json!({
            "name": "chat_send",
            "description": "Manda uma mensagem a um chat, como se a pessoa a escrevesse lá; o agente dele responde no chat. Para um agente que o seu chat recrutou, ela entra na fila dele como pergunta sua, e a resposta dele chega no seu chat quando ele terminar, sem você esperar.",
            "inputSchema": { "type": "object", "properties": { "chat": chat, "text": { "type": "string" } }, "required": ["chat", "text"] },
        }),
        json!({
            "name": "chat_queue",
            "description": "A mensagem que a pessoa deixou na fila de um agente (escrita enquanto um chat ainda respondia, ou enquanto um terminal esperava numa pergunta ou permissão), mostrada no fim da conversa com Enviar agora e Editar. `action` list (o padrão) diz o que está na fila; send_now a manda já, como o botão Enviar agora (Ctrl+Shift+Enter): num chat a resposta em curso para onde está e a mensagem vai como a próxima; num terminal esperando um menu, ele recebe Esc (recusa o pedido) e a mensagem entra assim que ele voltar ao prompt; edit a devolve à caixa da conversa, como Editar.",
            "inputSchema": { "type": "object", "properties": {
                "agent": name("o nome do chat ou do terminal, como list_agents mostra; vazio: a conversa aberta"),
                "action": { "type": "string", "enum": ["list", "send_now", "edit"] },
            } },
        }),
        json!({
            "name": "chat_command",
            "description": "Roda um comando com barra do chat, como se a pessoa o digitasse na caixa: login (abre o navegador; console ou sso depois), logout, status, mcp, doctor, update, clear (conversa nova no mesmo chat; a anterior fica na lista Conversas, com o título dela, para ler e continuar), model e effort (com o nome ou nível), help, btw <pergunta> (pergunta à parte ao Claude Code, mesmo trabalhando, sem entrar na conversa), usage (o consumo do plano: 5 horas e 7 dias), context (abre o painel Contexto). A saída aparece no chat, sem ir ao modelo. Outros /comandos (compact, os de .claude/commands) são mensagens ao agente: use chat_send.",
            "inputSchema": { "type": "object", "properties": { "chat": chat, "command": { "type": "string", "description": "Ex.: \"status\", \"/model opus\", \"login sso\"" } }, "required": ["command"] },
        }),
        json!({
            "name": "chat_context",
            "description": "O painel Contexto do chat do Claude Code: open e close mostram ou escondem o painel da direita, refresh lê de novo; sempre devolve quanto da janela está em uso, o valor de compactar automaticamente, as categorias e os conectores (servidores MCP) com estado e quantidade de ferramentas.",
            "inputSchema": { "type": "object", "properties": { "chat": chat, "state": { "type": "string", "enum": ["open", "close", "refresh"] } } },
        }),
        json!({
            "name": "chat_search",
            "description": "Procura texto nas conversas carregadas, ignorando maiúsculas e acentos; `chat` pode ser nome ou id e `limit` vai de 1 a 50 (padrão 20).",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "Texto a procurar" },
                "chat": { "type": "string", "description": "Nome ou id; vazio procura em todos os chats" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 20 },
            }, "required": ["query"] },
        }),
        json!({
            "name": "skills",
            "description": "As skills que o Claude Code iniciado pelo app recebe: list (padrão) lista, com as desligadas; open abre a pasta delas no gerenciador de arquivos; show abre o SKILL.md de `name` numa Árvore de Arquivos; enable e disable ligam e desligam `name` (desligada, fica no disco e fora dos próximos agentes); create faz a skill `name` de um modelo, sem nunca trocar uma que existe, e ela nasce desligada: só a pessoa (em Ajustes › Skills) ou um enable a liga. A pessoa é avisada de todo create, enable e disable. Vale para os agentes iniciados depois.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "open", "show", "enable", "disable", "create"], "default": "list" },
                "name": { "type": "string", "description": "A skill, como na lista; em create, só letras minúsculas, números e hífen (não no começo nem no fim), até 48 caracteres" },
                "description": { "type": "string", "description": "Só em create: para que a skill serve, numa linha de até 160 caracteres visíveis (todo agente novo lê essa linha das skills ligadas); o corpo se escreve no arquivo" },
            } },
        }),
        json!({
            "name": "voice_call",
            "description": "A chamada de voz do chat aberto: on liga, off desliga, mute e unmute o microfone, speakers_off e speakers_on o som. dictate_on e dictate_off ligam e desligam o Ditar da caixa: o que a pessoa fala vira texto na caixa, sem enviar.",
            "inputSchema": { "type": "object", "properties": {
                "state": { "type": "string", "enum": ["on", "off", "mute", "unmute", "speakers_off", "speakers_on", "dictate_on", "dictate_off"] },
            }, "required": ["state"] },
        }),
        json!({
            "name": "maestro_comment",
            "description": "Comentar para a Luna: envia ao chat da Luna um comentário sobre linhas de um arquivo (caminho, trecho em bloco de código e o comentário). Vai ao chat ligado à Árvore, senão ao chat em uso, senão a um novo, e abre o mini chat nele. Sem `tree`, usa a Árvore selecionada ou a primeira.",
            "inputSchema": { "type": "object", "properties": {
                "tree": name("o nome da Árvore de Arquivos; vazio: a selecionada, ou a única"), "path": { "type": "string", "description": "relativo à pasta da Árvore" }, "from_line": { "type": "number" }, "to_line": { "type": "number" }, "comment": { "type": "string" }
            }, "required": ["path", "from_line", "to_line", "comment"] },
        }),
        json!({
            "name": "set_setting",
            "description": "Muda um ajuste do app: theme (light, dark, system), language (auto, pt ou en: o idioma da interface e o da Luna; em auto a interface fica em português e a Luna fala no idioma em que a pessoa fala), voice (voicestudio, openai, codex: o motor da chamada; com o Codex a chamada não liga), dictation (local: o Ditar ouve com o modelo de fala do próprio app, neste computador, baixado no primeiro uso; call: com o motor da chamada), island (on, off: a ilha da Luna, um notch no topo da tela por cima de tudo com o resumo dos agentes, as perguntas pendentes, o chat novo e a voz), island_sound (on, off: os sons da ilha), island_volume (0 a 0.2; padrão 0.1), island_close_after (5, 10, 15 ou 30 segundos: quanto a ilha aberta espera para ficar compacta), island_compact_after (15, 30, 60, 300 ou 0 segundos: quanto a ilha compacta espera para virar o notch pequeno; 0 nunca), run_at_login (on, off: o MagoAgent abre ao entrar na conta do Windows, do macOS ou do Linux), island_place (top, bottom, left, right: a ilha no topo, embaixo crescendo para cima, ou grudada na lateral esquerda ou direita, onde fechada ou compacta fica em pé; reset: volta ao lugar padrão, o meio do topo do monitor do app, quando ela sumiu ou ficou fora da tela), island_page (home, chats, chat, new, github, spotify: abre a ilha nessa aba; home é o resumo, chats os agentes do app e as sessões do Claude Code de fora dele), island_feed (hide_all: oculta as linhas do resumo da aba Início até mudarem; show_hidden: traz as ocultas de volta), frame_rate (30, 60, 120, 144 ou 240: os quadros por segundo da ilha e das animações; mais fica mais suave e gasta mais processador), island_color (cor #rrggbb), island_tabs (a ordem dos botões do topo da ilha aberta, separados por vírgula, entre home, chat, chats, github, music e new, como new,home,chats; os que faltarem vêm depois na ordem padrão; vazio volta ao padrão), claude_hooks (install, remove, status: os hooks do MagoAgent no settings.json do Claude Code da pessoa, com backup e sem apagar nada, para a ilha mostrar as perguntas e permissões de qualquer sessão, o Claude Desktop incluso; só a pedido dela), register_mcp (claude ou codex: registra o MCP do MagoAgent no Claude Code, com --scope user, ou no Codex da pessoa, trocando um registro anterior de mesmo nome, para as sessões de fora do app usarem o canvas; no WSL quando o agente roda lá; só a pedido dela), unregister_mcp (claude ou codex: tira esse registro; só a pedido dela), voice_studio_url (o endereço do servidor do VoiceStudio, padrão http://127.0.0.1:3900), voice_studio_voice (o id da voz dele, da lista de Ajustes › Voz; alloy é a padrão), voice_studio_key (a chave de API dele, se pedir; vazio tira), terminal_history (1000, 5000, 10000), avatar (on, off: a barra da Luna por cima de tudo na tela), avatar_follow (on: a barra segue a janela em uso; off: fica onde está) zoom_step (de 2 a 50: quantos pontos de zoom um passo da roda do mouse muda) voice_mic (o microfone que a chamada e o Ditar ouvem, por parte do nome; auto usa o do sistema, menos um cabo virtual), ou favorite_folder (o caminho de uma pasta: entra nas favoritas do campo de pasta, no topo da lista Recentes, ou sai delas se já estava). Consumo: max_agents (quantos agentes podem rodar para a Luna recrutar mais um; 0 tira o teto), usage_stop (a porcentagem da janela de 5 horas do plano a partir da qual o app não recruta; 0 nunca para) e agent_mode (terminal ou chat: como os agentes recrutados rodam, num terminal com o Claude Code completo ou num chat leve do app); work_outside_temp (on, off: Ajustes › Agentes › Trabalho fora da pasta temporária; ligado, os agentes do app, os chats, a Luna e os recrutados, são instruídos a não guardar trabalho que precisa durar em /tmp ou na pasta temporária do sistema, que some ao reiniciar, e a usar a pasta do projeto, com os worktrees em <repo>/.magoagent/worktrees; ligado por padrão) update_check (sempre, ao abrir ou nunca: quando o app procura sozinho uma versão nova no GitHub; sempre é ao abrir e a cada hora) e recruit_model (o modelo dos agentes recrutados, por exemplo sonnet ou haiku; cli usa o da CLI). style_skill (o caminho do SKILL.md do seu estilo de código, que a etapa Padronização do fluxo manda o agente ler). Chat novo (Ajustes › Chat): chat_agent (claude ou codex), chat_folder (a pasta de trabalho; vazio: a padrão), chat_mode (auto ou bypass: o que o agente pode), chat_autocompact (100k a 1M: onde o Claude Code compacta sozinho; padrão volta ao do modelo), chat_panel (on, off: o painel Contexto). No Windows, wsl (auto: a distro padrão do WSL quando o Windows não tem o claude nem o codex; off: nunca; ou o nome de uma distro, como Ubuntu, para os agentes rodarem sempre nela). Voz (Ajustes › Ok Mago): ok_mago (on, off: dizer Ok Mago chama a Luna na chamada) e speak_answers (on, off: a chamada começa com os alto-falantes ligados). Seleção: window_outline (a borda azul de uma janela selecionada: animated, still ou none). Árvore de Arquivos: hidden_shown (os ocultos que ela ainda lista com os ocultos escondidos, separados por vírgula, como .claude, .idea; a .git fica oculta). Atalhos globais da ilha, que valem com qualquer programa na frente: shortcut_openChat (abre o chat da ilha), shortcut_goToAlert (vai à pergunta ou permissão pendente), shortcut_jumpToTerminal (abre o terminal da sessão), shortcut_nextPill, shortcut_prevPill e shortcut_muteToggle; o valor são as teclas (Ctrl+Alt+K: Ctrl, Alt ou Win com uma tecla), off ou on para desligar e ligar, ou default para voltar ao padrão. wipe_data (Limpar todos os dados) não é feito por aqui: só a pessoa, em Ajustes › Dados.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "enum": ["theme", "language", "voice", "dictation", "voice_studio_url", "voice_studio_voice", "voice_studio_key", "terminal_history", "avatar", "avatar_follow", "island", "island_sound", "island_volume", "island_close_after", "island_compact_after", "run_at_login", "island_place", "island_page", "wipe_data", "island_feed", "frame_rate", "island_color", "island_tabs", "favorite_folder", "zoom_step", "max_agents", "usage_stop", "agent_mode", "work_outside_temp", "update_check", "recruit_model", "voice_mic", "hidden_shown", "window_outline", "style_skill", "chat_agent", "chat_folder", "chat_mode", "chat_autocompact", "chat_panel", "wsl", "ok_mago", "speak_answers", "claude_hooks", "codex_hooks", "register_mcp", "unregister_mcp", "shortcut_openChat", "shortcut_goToAlert", "shortcut_jumpToTerminal", "shortcut_nextPill", "shortcut_prevPill", "shortcut_muteToggle"] },
                "value": { "type": "string" },
            }, "required": ["name", "value"] },
        }),
        json!({
            "name": "demands",
            "description": "O que espera a pessoa, do mais urgente ao menos: pedidos de permissão, perguntas, erros, agentes que terminaram ou encerraram; cada um com os pontos de atenção calculados dos dados (comando destrutivo, caminho fora da pasta do agente, rede, credenciais, parado há muito tempo). Com `agent` e `answer` (allow ou deny) responde ao pedido de permissão desse agente, se ele ainda espera pelo app (`reason` vai ao agente quando nega); com `choice`, escolhe uma opção da pergunta dele ou do menu na tela do terminal dele, de qualquer espaço, pelo texto ou pelo número (a lista mostra as opções), ou Permitir e Negar; só com `agent`, traz também os últimos eventos dele. No fim vêm as sessões de fora do app (as que os hooks do Claude Code avisam), cada uma com o estado e a última atividade.",
            "inputSchema": { "type": "object", "properties": {
                "agent": { "type": "string", "description": "o nome do terminal ou do chat" },
                "answer": { "type": "string", "enum": ["allow", "deny"] },
                "reason": { "type": "string" },
                "choice": { "type": "string", "description": "o texto ou o número (de 1) da opção, como a lista mostra" },
            } },
        }),
        json!({
            "name": "outside_message",
            "description": "Manda uma mensagem da pessoa a uma sessão do Claude Code de fora do app (as que demands lista no fim), como a caixa da conversa dela na ilha. Se a sessão roda no tmux e nada espera a pessoa na tela dela, o texto é digitado no terminal com o Enter na hora; senão fica na fila e entra quando o Claude terminar a vez (uma sessão parada só recebe quando trabalhar de novo e terminar). A resposta diz qual foi. Claude Desktop, Cursor e Hermes não recebem: responda na janela deles.",
            "inputSchema": { "type": "object", "properties": {
                "session": name("o nome da sessão como demands mostra (Claude Code · pasta), a pasta ou parte dela; vazio: a única"),
                "text": name("a mensagem"),
            }, "required": ["text"] },
        }),
        json!({
            "name": "connection_history",
            "description": "O que dois agentes conversaram pela conexão entre eles (ask_agent / magoagent ask): as últimas mensagens, das mais antigas às mais novas, cada uma com quando, o sentido (quem → quem) e o resumo (a pergunta, ou como a resposta voltou).",
            "inputSchema": { "type": "object", "properties": {
                "a": { "type": "string", "description": "o nome de um dos terminais" },
                "b": { "type": "string", "description": "o nome do outro" },
                "limit": { "type": "number", "description": "quantas mensagens, no máximo (padrão 10, até 50)" },
            }, "required": ["a", "b"] },
        }),
        json!({
            "name": "usage",
            "description": "O consumo: quanto do limite do plano já foi (janela de 5 horas, com a hora do reinício, e semana), quantos agentes rodam e o teto, e o modelo, o contexto e o custo estimado de cada agente. Vem do que as sessões do Claude Code informam; sem leitura ainda, diz isso. Consulte antes de recrutar ou de delegar algo grande.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
        json!({
            "name": "usage_refresh",
            "description": "Lê de novo o uso dos planos (o botão Atualizar do detalhe Uso dos agentes, no rodapé da lateral): pergunta ao Claude Code e ao Codex quanto da sessão e da semana já foi. O app já faz isso a cada 5 minutos; use quando o número estiver velho. A resposta vem em alguns segundos: depois consulte `usage`.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
        json!({
            "name": "timeline",
            "description": "A linha do tempo dos agentes (\"o que aconteceu na última hora?\", \"o que o Revisor fez hoje?\"): os eventos recentes, do mais antigo ao mais novo, com a hora local na frente; filtra por agente, tipo e minutos. Com mais de 5 eventos, começa por um resumo das contagens (ferramentas, pedidos de permissão, erros, agentes).",
            "inputSchema": { "type": "object", "properties": {
                "agent": { "type": "string", "description": "nome ou id do agente" },
                "kind": { "type": "string", "enum": ["tool_started", "tool_ended", "permission", "question", "working", "finished", "error", "started", "ended", "message", "task"] },
                "minutes": { "type": "number", "description": "janela em minutos (1 a 1440)" },
                "limit": { "type": "number", "description": "quantidade máxima (padrão 20, de 1 a 100)" }
            } },
        }),
        json!({
            "name": "command",
            "description": "Roda um comando da paleta de comandos (Ctrl+/), como a pessoa ao escolher a linha: dark_mode (alterna o tema), export (abre o diálogo Exportar imagem), undo, redo, zoom_in, zoom_out, zoom_reset (100%), zoom_fit (ver tudo), select_all, clear (limpa o canvas; dá para desfazer), tool_* (escolhe a ferramenta de desenho da pessoa), grid (liga ou desliga a grade), show_hints (as dicas), lock_all, unlock_all e new_chat. Os de elementos valem para os `elements`, que passam a ser a seleção da pessoa, ou sem eles para o que ela tem selecionado: zoom_selection (ver a seleção), duplicate, delete, ungroup, lock_selection (trava ou destrava), remove_connections (corta todas as cordas deles) e layer_front, layer_forward, layer_backward, layer_back (a ordem das camadas). Salvar, abrir, conectar, desconectar e agrupar ficam em save_file, open_file, connect, disconnect e canvas_group. No meio de um gesto da pessoa no canvas (arrastar, girar, redimensionar) o comando é recusado: tente de novo.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": commands },
                "elements": { "type": "array", "items": { "type": "string" }, "description": "nos comandos de elementos: em quais ele vale (ids ou nomes de nós), que viram a seleção; vazio: o que está selecionado" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "history",
            "description": "Desfaz (undo) ou refaz (redo) a última mudança no canvas. `versions` lista o histórico do desenho em uso (as últimas 20 versões salvas, no máximo uma a cada 5 minutos, as de Ajustes › Dados) e `restore` troca o desenho pela versão `version` (o número que `versions` mostra); undo desfaz a restauração.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["undo", "redo", "versions", "restore"] },
                "version": { "type": "integer", "description": "restore: o número da versão, como versions mostra" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "minimap",
            "description": "Abre ou fecha o minimapa do canvas (o painel no canto de baixo à direita). Sem `open`, alterna.",
            "inputSchema": { "type": "object", "properties": { "open": { "type": "boolean" } } },
        }),
        json!({
            "name": "sidebar",
            "description": "A lateral dos espaços, como a pessoa a usa: `next` vai ao próximo agente que precisa dela (o botão \"Ir para o próximo\" do cartão Precisa de você, o mesmo que Ctrl+Shift+A: troca de espaço se preciso e centraliza o cartão dele); `agents_open` e `agents_close` abrem ou recolhem a seção Agentes deste espaço (fica salvo); `usage_open` e `usage_close` abrem ou fecham o detalhe do uso dos planos no rodapé; `team_open` e `team_close` abrem ou recolhem, sob o Maestro `team` (o nome dele na lista, ou all), os agentes que ele recrutou (a linha \"3 agentes\" com a seta, fechada até ser aberta; fica salvo e vale também para a lista de Chats); `status` diz quantos agentes precisam da pessoa (em todos os espaços) e lista os agentes deste espaço com o estado. Para centralizar um agente da lista, use `focus_canvas`.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["status", "next", "agents_open", "agents_close", "usage_open", "usage_close", "team_open", "team_close"] },
                "team": name("team_open e team_close: o Maestro (o nome dele na lista) ou all"),
            }, "required": ["action"] },
        }),
        json!({
            "name": "panel",
            "description": "O painel à direita da janela (o botão na barra de título): changes (Alterações: os arquivos mudados nas pastas das Árvores do canvas ou de um projeto, com o diff colorido, a busca por nome ou trecho de código e a revisão; abre em tela cheia, por cima do canvas, com a lista de arquivos à esquerda e o diff à direita) ou note (Nota rápida: texto simples da pessoa; o texto em si fica na ferramenta quick_note), ao lado do canvas, ou doubts (Dúvidas: as perguntas dos agentes, também por cima do modo chat; as perguntas em si ficam na ferramenta doubts), ou commands (Comandos: os terminais que rodam comandos, como testes e servidores, fora do canvas; cada um abre como sanfona com a saída ao vivo; terminal_menu dock move um terminal entre o canvas e este painel), ou performance (Desempenho: a CPU e a memória do app e de cada terminal, os quadros por segundo e as leituras da cena, ao vivo; os números em si ficam na ferramenta performance). As tarefas dos agentes ficam na ferramenta tasks, sem painel. `open` true abre, false fecha, sem `open` alterna; sem `name` e sem `open` (ou false) fecha o que estiver aberto. `width` muda a largura do painel, como puxar a borda esquerda dele (0 volta à padrão, 340). `worktree` abre Alterações num worktree dos repositórios (o nome da pasta, o ramo ou o caminho; todos volta às Árvores do canvas); a lista está em changes_review projects. `fullscreen` true mostra Alterações em tela cheia (o padrão ao abrir) e false no painel lateral, como o botão Restaurar; fica salvo.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "enum": ["changes", "commands", "note", "performance", "doubts"] },
                "open": { "type": "boolean" },
                "width": { "type": "number", "description": "a largura do painel em pixels (de 300 até deixar 360 ao canvas); 0 volta à padrão" },
                "worktree": name("Alterações: o worktree a mostrar (nome da pasta, ramo ou caminho); todos: as Árvores do canvas"),
                "fullscreen": { "type": "boolean", "description": "Alterações: true em tela cheia, false no painel lateral" },
            } },
        }),
        json!({
            "name": "quick_note",
            "description": "A Nota rápida (o botão ao lado de Alterações, na barra de título): um bloco de texto simples da pessoa, sem markdown, guardado com as preferências. show abre o painel; get lê o texto; set troca o texto por `text`; append junta `text` numa linha embaixo; to_canvas leva o texto para o canvas como uma nota (mostrada como foi digitada, sem markdown) e esvazia o painel.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["show", "get", "set", "append", "to_canvas"] },
                "text": { "type": "string", "description": "set e append: o texto" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "changes_review",
            "description": "A revisão do painel Alterações, como num pull request. projects (ou worktrees) lista os projetos: os checkouts dos repositórios das Árvores do canvas, das pastas dos agentes e das pastas recentes e favoritas (o principal e os worktrees dos agentes, em .magoagent/worktrees) com o ramo, o escolhido com *; com `project`, escolhe um (o nome da pasta, o ramo ou o caminho de qualquer pasta git; todos volta às Árvores). branches lista os ramos locais do projeto escolhido, com * no que serve de comparação; `base` em qualquer ação compara o projeto com esse ramo (tudo o que mudou desde que o projeto saiu dele, commitado ou não, como num pull request) e HEAD volta ao último commit (só o que não foi commitado). fullscreen mostra Alterações em tela cheia, a lista de arquivos à esquerda e o diff à direita (`on` false volta ao painel lateral; sem `on` alterna). comment junta à revisão um comentário nas linhas `from` a `to` do arquivo alterado `path` (o caminho a partir da pasta, ou o fim dele), com o trecho do diff e o que está errado em `note`; list mostra os comentários numerados; remove tira o de número `index`; clear tira todos. send manda a revisão ao agente `agent` (nome ou id; vazio: o escolhido no painel ou o primeiro que trabalha na pasta) numa mensagem só: cada comentário com arquivo:linhas, o trecho e a nota, e a observação geral `note`; usa os comentários juntados ou, com `comments`, só esses (e os juntados ficam). pr pede ao agente uma análise de PR de todo o diff do worktree escolhido (ou das pastas das Árvores): bugs, riscos, testes faltando, por arquivo:linha. validate avisa o agente `agent` que o diff foi revisado e está validado, com a pasta, o ramo, a comparação e quantos arquivos (e a observação geral, se houver); não commita nada e é recusado enquanto a revisão tem comentários a enviar. `project` (ou `worktree`) em qualquer ação escolhe antes o projeto.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["projects", "worktrees", "branches", "fullscreen", "comment", "list", "remove", "clear", "send", "validate", "pr"] },
                "project": name("o projeto (nome da pasta, ramo ou caminho de uma pasta git); todos: as Árvores do canvas"),
                "worktree": name("o mesmo que project"),
                "base": name("o ramo com que o projeto escolhido é comparado; HEAD: o último commit"),
                "on": { "type": "boolean", "description": "fullscreen: true em tela cheia, false no painel lateral (vazio: alterna)" },
                "path": name("comment: o arquivo alterado"),
                "from": { "type": "integer", "description": "comment: a primeira linha (a primeira do arquivo é 1)" },
                "to": { "type": "integer", "description": "comment: a última linha (vazio: só `from`)" },
                "note": name("comment: o que está errado; send: a observação geral"),
                "index": { "type": "integer", "description": "remove: o número do comentário, como list mostra" },
                "agent": name("send, validate, pr: o agente que recebe (nome ou id)"),
                "comments": { "type": "array", "description": "send: os comentários a mandar no lugar dos juntados", "items": { "type": "object", "properties": {
                    "path": { "type": "string" }, "from": { "type": "integer" }, "to": { "type": "integer" }, "note": { "type": "string" },
                }, "required": ["path", "from", "note"] } },
            }, "required": ["action"] },
        }),
        json!({
            "name": "file_tree",
            "description": "A árvore de arquivos do canvas (a árvore de uma pasta, com o estado do git de cada arquivo). create cria uma na pasta `path`; list mostra a pasta, o ramo e as linhas à vista (> pasta fechada, v aberta; M modificado, A adicionado, D excluído, R renomeado, U não rastreado, ! em conflito); expand e collapse abrem e fecham a pasta `path`; collapse_all recolhe tudo; navigate entra na pasta `path` e back volta para a de cima (forward desfaz); refresh lê de novo; open abre o arquivo `path` como o clique duplo (no painel de código da árvore); root troca a pasta raiz por `path`; hidden mostra ou esconde os arquivos ocultos (`show`); sort ordena por `by` (`reverse` inverte); new_file e new_folder criam `name` na pasta `path`; rename renomeia `path` para `name`; delete manda `path` para a lixeira; copy, cut e paste copiam, recortam e colam `path`; editor mostra, esconde ou alterna (`show`) o painel de edição à direita da árvore (open abre o arquivo `path` nele: texto editável, foto ou PDF), save salva o arquivo da aba à frente e close_file fecha a aba de `path`; changes lista os arquivos alterados contra o HEAD (uma linha cada: a letra do git e o caminho; show true abre o painel Alterações na árvore, show false fecha; com `path` abre o diff daquele arquivo); annotate liga (show false desliga) a coluna de autor e data de cada linha do arquivo `path`, aberto no painel; branches lista os ramos locais do repositório (o atual com *) e checkout `name` troca para um deles (recusa, dizendo por quê, se há mudanças que a troca sobrescreveria); search procura arquivos pelo nome sob a pasta mostrada (`query`; vazio limpa a busca) e devolve as ocorrências com a pasta de cada uma; find_in_files é o Localizar nos Arquivos (Ctrl+Shift+F): procura o texto `query` nos arquivos da raiz, sem as pastas excluídas (`case` diferencia maiúsculas, `words` só palavras inteiras, `regex` expressão regular, `mask` limita os arquivos, ex.: *.rs, `multiline` deixa a busca atravessar linhas, e `path` ou `scope` directory limitam a uma pasta), abre a janela com a mesma busca e devolve as ocorrências (arquivo:linha: texto); usages lista os usos do nome `name` declarado ou usado no arquivo `path`, como o Ctrl+clique na declaração (arquivo:linha: texto); history lista os commits que mexeram na declaração `name` do arquivo `path` (ou nas linhas `from` a `to` dele), com autor, quando e a mensagem, e com `commit` (o hash) devolve o que esse commit mudou no arquivo e abre isso numa aba; diff abre numa aba o diff lado a lado do arquivo `path` contra o HEAD (como Ctrl+D), com destaque por linha e por palavra, as duas colunas rolando juntas, a da direita (o arquivo atual) editável, e lista as mudanças (`collapse` false mostra os trechos iguais inteiros; o padrão, true, os recolhe deixando 4 linhas de contexto em volta de cada mudança, como o \"Recolher trechos sem mudança\"); hunks só lista as faixas alteradas do arquivo contra o HEAD (as mesmas dos marcadores verdes, azuis e cinza da margem do editor: número, tipo e linhas); revert_hunk desfaz a mudança de número `index` (a de hunks, a partir de 1) e grava o arquivo, recusando se ele tiver mudanças não salvas no editor; problems lista os problemas (erros e avisos, como o IntelliJ: o servidor de linguagem, quando instalado, e a checagem de sintaxe local de PHP, JS/TS, JSON, Rust, Go, Python, C/C++, C#, Java, Kotlin, Swift, Dart e CSS: parêntese, chave, colchete, aspas ou comentário aberto e JSON inválido) do arquivo `path` ou, sem `path` (ou com uma pasta), dos arquivos da raiz, com a linha e a coluna (a primeira é 1) e a mensagem de cada um; no editor eles aparecem sublinhados em ondas, com a contagem no canto e marcas na barra de rolagem, F2 e Shift+F2 vão ao próximo e ao anterior, e na árvore o arquivo e as pastas dele ficam em vermelho; open com `line` abre o arquivo nessa linha; close fecha a árvore. Conflitos de um merge ou de um stash na pasta da árvore: conflicts lista os arquivos em conflito e, com `path`, os conflitos desse arquivo numerados, com as linhas de cada lado; resolve resolve o arquivo `path` e já o marca como resolvido (git add): `side` mine fica com a minha versão inteira e theirs com a deles, ou `picks` responde conflito por conflito, na ordem (as alterações sem conflito dos dois lados entram sozinhas); merge abre para a pessoa a janela de mesclagem de `path`, com as três versões lado a lado, ou, sem `path`, a janela Conflitos com a lista. `tree` é o nome da pasta, o caminho ou o id da árvore (vazio: a selecionada ou a única). `path` sem caminho completo vale dentro da pasta mostrada.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["create", "list", "expand", "collapse", "collapse_all", "navigate", "back", "forward", "refresh", "open", "root", "hidden", "sort", "new_file", "new_folder", "rename", "delete", "copy", "cut", "paste", "search", "branches", "checkout", "annotate", "changes", "find_in_files", "usages", "history", "problems", "diff", "hunks", "revert_hunk", "editor", "save", "close_file", "close", "conflicts", "resolve", "merge"] },
                "tree": name("o nome da pasta da árvore, o caminho dela ou o id; vazio: a ligada a você por corda, a selecionada, ou a única do canvas"),
                "path": { "type": "string" },
                "name": { "type": "string", "description": "new_file, new_folder, rename: o nome; checkout: o ramo; usages, history: o nome declarado" },
                "query": { "type": "string", "description": "search: parte do nome do arquivo; vazio limpa a busca. find_in_files: o texto a localizar. db_query: use `query` para a consulta SELECT" },
                "case": { "type": "boolean", "description": "find_in_files: diferencia maiúsculas de minúsculas" },
                "words": { "type": "boolean", "description": "find_in_files: só palavras inteiras" },
                "regex": { "type": "boolean", "description": "find_in_files: `query` é uma expressão regular" },
                "mask": { "type": "string", "description": "find_in_files: máscara de arquivo, ex.: *.rs, *.toml" },
                "multiline": { "type": "boolean", "description": "find_in_files: a busca atravessa linhas (a quebra de linha vale como texto, ^ e $ valem em cada linha)" },
                "scope": { "type": "string", "enum": ["project", "directory"], "description": "find_in_files: project (padrão sem path) procura a raiz inteira; directory procura só a pasta `path` (padrão com path), como a aba Diretório" },
                "line": { "type": "integer", "description": "open: a linha (a primeira é 1); annotate: a linha cujo commit se quer" },
                "index": { "type": "integer", "description": "revert_hunk: o número da mudança, como hunks a lista (a primeira é 1)" },
                "from": { "type": "integer", "description": "history: a primeira linha do trecho (a primeira do arquivo é 1)" },
                "to": { "type": "integer", "description": "history: a última linha do trecho" },
                "commit": { "type": "string", "description": "history: o hash do commit cujo diff do arquivo se quer" },
                "collapse": { "type": "boolean", "description": "diff: true (padrão) recolhe os trechos sem mudança, false mostra tudo" },
                "show": { "type": "boolean", "description": "hidden: true mostra os arquivos ocultos, false esconde" },
                "by": { "type": "string", "enum": ["name", "kind", "modified", "created", "size"] },
                "reverse": { "type": "boolean", "description": "sort: ordem invertida" },
                "side": { "type": "string", "enum": ["mine", "theirs"], "description": "resolve: o arquivo inteiro fica com a minha versão ou com a deles" },
                "picks": { "type": "array", "items": { "type": "string", "enum": ["mine", "theirs", "both", "both_theirs_first", "base"] }, "description": "resolve: uma escolha por conflito do arquivo, na ordem em que conflicts os lista" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "stop_all",
            "description": "Parar tudo: todos os agentes param onde estão. Os chats param a resposta, os agentes em terminal recebem Esc, a fila e as mensagens que esperavam são descartadas, e as perguntas entre agentes acabam sem resposta (nenhuma resposta acorda quem recrutou). Depois, nada continua sem uma mensagem nova da pessoa. Use sempre que a pessoa pedir para parar tudo ou parar os agentes; você também para, então não chame mais nada depois.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
        json!({
            "name": "doubts",
            "description": "A tela Dúvidas: as perguntas que você deixa para a pessoa enquanto trabalha, sem parar (para uma pergunta que trava o trabalho, use ask_person). add acrescenta `questions` (textos, ou {question, options, recommendation}: as respostas sugeridas viram botões; a sua recomendação vai em recommendation, não na pergunta nem nas opções, e aparece à parte) e abre o painel, no canvas e no modo chat; a pessoa responde lá e as respostas chegam a você numa mensagem, só as respondidas ou todas (as sem resposta ficam para você decidir). list mostra as suas com o que já foi respondido; remove tira as que não precisa mais (ids, ou todas). answer (id, answer) e send (agent, all) são o que a pessoa faz no painel. Quando a pessoa pedir um .md de dúvidas, use esta tela.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["add", "list", "answer", "send", "remove"] },
                "questions": { "type": "array", "items": { "anyOf": [
                    { "type": "string" },
                    { "type": "object", "properties": { "question": { "type": "string" }, "options": { "type": "array", "items": { "type": "string" } }, "recommendation": { "type": "string", "description": "o que você escolheria e por quê" } }, "required": ["question"] },
                ] }, "description": "add: as perguntas" },
                "ids": { "type": "array", "items": { "type": "integer" }, "description": "remove: quais (vazio: todas as suas)" },
                "id": { "type": "integer", "description": "answer: a dúvida respondida" },
                "answer": { "type": "string", "description": "answer: a resposta" },
                "agent": name("send, list: o nome do agente (vazio: você)"),
                "all": { "type": "boolean", "description": "send: true manda todas (as sem resposta como decisão do agente); false, só as respondidas" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "tasks",
            "description": "As tarefas: o que foi pedido a quem, em que estado está e do que depende. create cria (title; owner é o nome de um terminal ou chat; send true entrega o texto da tarefa ao responsável, no terminal ou no chat dele, com o id e como avisar o estado); update muda state, note (por que bloqueou ou falhou), owner, title, description, parent, deps (substitui) ou artifacts (acrescenta), e send true entrega de novo; list lista uma tarefa por linha, as travadas primeiro, filtrando por state e owner; get traz uma inteira, com os pontos de atenção. Regras: concluída, falhou e cancelada só reabrem para pending; in_progress com dependência não concluída fica blocked com a razão e volta a pending quando as dependências concluem; ciclo de dependências e tarefa-mãe inexistente são recusados. Um agente num terminal usa esta mesma ferramenta para dizer em que pé está a tarefa dele.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["create", "update", "list", "get"] },
                "id": { "type": "string", "description": "update, get: o id da tarefa (t1, t2…)" },
                "title": { "type": "string" },
                "description": { "type": "string" },
                "owner": { "type": "string", "description": "o nome do terminal ou do chat responsável; em list, filtra por ele" },
                "state": { "type": "string", "enum": ["pending", "in_progress", "waiting_agent", "waiting_approval", "in_review", "in_test", "blocked", "done", "failed", "cancelled"], "description": "update: o estado novo; list: filtra por ele" },
                "note": { "type": "string", "description": "por que está nesse estado (por que bloqueou, por que falhou)" },
                "parent": { "type": "string", "description": "o id da tarefa-mãe; vazio tira" },
                "deps": { "type": "array", "items": { "type": "string" }, "description": "os ids das tarefas de que esta depende" },
                "artifacts": { "type": "array", "items": { "type": "string" }, "description": "arquivos, diff, navegador ou conversa que a tarefa produziu" },
                "requester": { "type": "string", "description": "create: quem pediu, se não foi você" },
                "send": { "type": "boolean", "description": "entrega a tarefa ao responsável" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "flow",
            "description": "O fluxo de 12 etapas de uma implementação (uma tarefa com `flow`): Planejar, Analisar codebase, Arquitetar, Dúvidas (a pessoa), Delegação e implementação, Testes, Validar onde é usado, Padronização, Revisor ponytail, Navegador e cenários, Code review do agente, Code review humano (a pessoa). O app guarda o estado e devolve o brief de cada etapa; quem executa é você e os agentes. start cria a tarefa-mãe (title, description, folder: o repositório) na etapa 1 e devolve o brief. advance anda: result ok exige a nota `<id>-<código da etapa>` no fichário (binder), grava o evento e devolve o brief da próxima; result fail (com note, o motivo) volta à implementação nas etapas 6 a 12 e repete a etapa nas de 1 a 4, e grava a lição em `licoes-<projeto>`; 3 falhas seguidas na mesma etapa bloqueiam a tarefa. Na etapa 5 passe `branches` (os ramos mago/<nome> dos agentes); na 12, `ok` junta esses ramos no ramo atual de `folder` (git merge --no-ff); num conflito o merge é desfeito e a tarefa fica bloqueada com os arquivos. owner e send entregam o brief ao agente. status mostra as 12 etapas de uma tarefa (id) ou uma linha por fluxo.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["start", "advance", "status"] },
                "id": { "type": "string", "description": "advance, status: o id da tarefa-mãe do fluxo" },
                "title": { "type": "string", "description": "start" },
                "description": { "type": "string", "description": "start: o pedido da pessoa" },
                "folder": { "type": "string", "description": "start, advance: o repositório do projeto (onde o diff e a junção dos ramos acontecem)" },
                "result": { "type": "string", "enum": ["ok", "fail"], "description": "advance" },
                "note": { "type": "string", "description": "advance: o resumo (ok) ou o motivo (fail)" },
                "branches": { "type": "array", "items": { "type": "string" }, "description": "advance: os ramos mago/<nome> das fatias; acrescenta" },
                "owner": { "type": "string", "description": "advance: o terminal ou chat que faz a próxima etapa" },
                "send": { "type": "boolean", "description": "advance: entrega o brief ao responsável (owner)" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "binder",
            "description": "O fichário: notas com nome, em Markdown, guardadas entre as sessões (decisões, pendências, contexto de um projeto), para a Luna e os agentes lerem e escreverem. Não são as notas adesivas do canvas. list traz o nome, o tamanho e a primeira linha de cada nota; read lê uma; write grava (substitui) e append acrescenta ao fim, até 64 KB por nota; delete tira a nota do fichário e a guarda na pasta recuperados.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "read", "write", "append", "delete"] },
                "name": { "type": "string", "description": "o nome da nota (vira um nome de arquivo seguro: sem acentos, minúsculo)" },
                "text": { "type": "string", "description": "write, append: o texto, em Markdown" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "workspaces",
            "description": "Os espaços de trabalho, cada um um projeto com o seu desenho, a sua pasta raiz e uma cor: list mostra todos (o que está na tela e quantos agentes rodam e precisam da pessoa em cada um); switch mostra o espaço `name`; create cria o espaço `name` na pasta `folder` e o mostra; rename dá a ele o nome `new_name`; color troca a cor (`color`, #rrggbb); remove tira o espaço da lista e encerra os terminais dele (o desenho fica no disco; o último espaço não sai). Trocar de espaço não para os agentes: os terminais dos outros espaços continuam rodando.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "switch", "create", "rename", "color", "remove"] },
                "name": { "type": "string", "description": "o nome do espaço (o novo, em create)" },
                "new_name": { "type": "string", "description": "rename: o nome novo" },
                "folder": { "type": "string", "description": "create: a pasta raiz, onde os terminais e árvores novos dele começam" },
                "color": { "type": "string", "description": "color: a cor nova, #rrggbb" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "floors",
            "description": "Os andares do espaço de trabalho na tela: o Térreo (o desenho do espaço) e os andares acima dele, cada um um desenho completo com nome, cor, câmera e nós. list mostra todos (o que está na tela e quantos itens); switch mostra o andar `name` (\"Térreo\" volta ao térreo); create cria o andar `name` e o mostra (`clone_ground` copia o layout do Térreo); rename dá a ele o nome `new_name`; delete apaga o andar e tudo o que está nele; move põe o andar na `position` (1 é o logo acima do Térreo). Trocar de andar não para os agentes: os terminais dos andares fora da vista continuam rodando.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "switch", "create", "rename", "delete", "move"] },
                "name": { "type": "string", "description": "o nome do andar (o novo, em create)" },
                "new_name": { "type": "string", "description": "rename: o nome novo" },
                "clone_ground": { "type": "boolean", "description": "create: copia o layout do Térreo para o andar novo" },
                "position": { "type": "integer", "description": "move: a posição, contada do Térreo para cima (1 é o primeiro andar acima)" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "workspace_groups",
            "description": "Os grupos da barra lateral dos espaços de trabalho (Novo grupo): um título com nome, que recolhe e expande, sob o qual ficam espaços. list mostra os grupos e o que há em cada um; create cria o grupo `name`; rename dá a ele `new_name`; toggle recolhe ou expande; remove apaga o grupo (os espaços dele ficam sem grupo, nenhum é removido); move põe o espaço `space` dentro do grupo `group`, ou, sem `group`, fora de qualquer grupo.",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["list", "create", "rename", "toggle", "remove", "move"] },
                "name": { "type": "string", "description": "o nome do grupo (o novo, em create)" },
                "new_name": { "type": "string", "description": "rename: o nome novo" },
                "space": { "type": "string", "description": "move: o nome do espaço" },
                "group": { "type": "string", "description": "move: o nome do grupo; vazio tira o espaço do grupo" },
            }, "required": ["action"] },
        }),
        json!({
            "name": "workspace_menu",
            "description": "O menu de um espaço de trabalho: pin e unpin (Fixar e Desfixar: o espaço fixado vai para Fixados, no alto da lista); duplicate (cópia dele e do desenho, \"<nome> cópia\"); copy_path (devolve a pasta raiz); export (grava o espaço, com o desenho, no arquivo `path`); import (cria um espaço novo do arquivo `path`, com os terminais e navegadores descarregados); unload (Descarregar: encerra os terminais e navegadores do espaço sem tirá-los do desenho; Recarregar num deles o inicia).",
            "inputSchema": { "type": "object", "properties": {
                "action": { "type": "string", "enum": ["pin", "unpin", "duplicate", "copy_path", "export", "import", "unload"] },
                "name": { "type": "string", "description": "o nome do espaço (não vale em import)" },
                "path": { "type": "string", "description": "export, import: o arquivo" },
            }, "required": ["action"] },
        }),
    ];

    add_app_shortcuts(&mut tools);
    add_chat_list_settings(&mut tools);
    tools
}

/// `set_setting` also sets how Conversas lists the chats (chat/list/display.rs, the list's Exibição button).
fn add_chat_list_settings(tools: &mut [Value]) {
    let Some(tool) = tools.iter_mut().find(|tool| tool["name"] == "set_setting") else { return };

    if let Some(names) = tool["inputSchema"]["properties"]["name"]["enum"].as_array_mut() {
        names.extend(
            ["chat_list_density", "chat_list_group", "chat_list_order", "chat_list_agent", "chat_list_space", "chat_list_luna"].map(|name| json!(name)),
        );
    }

    let more = " Conversas, a lista da página Chats (o botão Exibição dela): chat_list_density (comfortable ou compact: compacta é uma linha por \
                chat, sem a última mensagem), chat_list_group (space, folder ou day: seções recolhíveis por espaço, por pasta de trabalho ou \
                por dia; off: uma lista só; on: volta a agrupar), chat_list_order (created, recent ou name: a ordem de criação, a atividade mais \
                recente primeiro ou o nome), chat_list_agent (all, claude ou codex: só os chats desse agente), chat_list_space (this: só o que é do espaço na tela; all: de todos) e chat_list_luna (on, off: a Luna, \
                o mini mago à esquerda de cada linha).";

    if let Some(description) = tool["description"].as_str().map(|text| format!("{text}{more}")) {
        tool["description"] = json!(description);
    }
}

/// `set_setting` also sets the app's own shortcuts (Ajustes › Atalhos), named from their table.
fn add_app_shortcuts(tools: &mut [Value]) {
    let Some(tool) = tools.iter_mut().find(|tool| tool["name"] == "set_setting") else { return };
    let app = &crate::app::hotkeys::local::APP;

    if let Some(names) = tool["inputSchema"]["properties"]["name"]["enum"].as_array_mut() {
        names.extend(app.iter().map(|def| json!(format!("shortcut_{}", def.id))));
    }

    let list: Vec<String> = app.iter().map(|def| format!("shortcut_{} ({})", def.id, def.label.to_lowercase())).collect();

    let more = format!(
        " Atalhos do app, que valem na janela dele: {}. O valor são as teclas (Ctrl+S, Ctrl+Shift+K, Shift+1, F2), none para deixar sem tecla ou \
         default para o padrão; vale também para os globais. Teclas que já são de outro atalho, as fixas (as letras das ferramentas, Esc, Enter, \
         Delete, as setas, Ctrl+C, Ctrl+X, Ctrl+V) e as do sistema (Alt+Tab, Alt+F4) são recusadas, dizendo de quem são.",
        list.join(", ")
    );

    if let Some(description) = tool["description"].as_str().map(|text| format!("{text}{more}")) {
        tool["description"] = json!(description);
    }
}

/// What `integrations` says; Hermes's part follows `hermes::available()`.
fn integrations_description() -> String {
    let hermes = if crate::app::integrations::hermes::available() {
        "`integration` hermes (o Hermes Agent na ilha): status diz se o plugin está instalado e ligado; on e off ligam e desligam a pílula; install põe o plugin em ~/.hermes/plugins/magoagent e o liga em plugins.enabled (com backup do config.yaml); remove tira só o que é nosso."
    } else {
        "`integration` hermes (o Hermes Agent na ilha) está desativado por enquanto: responde só que está desativado."
    };

    format!("{BEFORE_HERMES}{hermes}{AFTER_HERMES}")
}

const BEFORE_HERMES: &str = "Ajustes › Integrações, os serviços de fora que a ilha mostra. `integration` github: status (o padrão) diz quem está conectado e lista os pull requests abertos da pessoa com o estado dos checks e da revisão, os que pedem a revisão dela, o CI da branch principal dos repositórios dela, a atividade e como foi a última escrita; on e off ligam e desligam; test pergunta ao GitHub quem é o token e busca os pull requests de agora; remove_token tira o token do cofre do sistema; prs lista os pull requests da aba GitHub da ilha (os mudados por último, abertos, mesclados ou fechados, e os que pedem a revisão dela) com estado, branches, quando mudou, checks, conflito e se precisa dela (`filter` all, open, needs_you ou closed; needs_you: checks falharam, conflito, mudanças pedidas ou revisão pedida a ela); pr com `pr` (dono/repo#número ou o endereço) lê a descrição em Markdown e o que bloqueia o pull request (a primeira leitura só pede ao GitHub: chame de novo em alguns segundos); pr_body com `pr` e `text` troca a descrição inteira por `text`; pr_comment com `pr` e `text` comenta; pr_approve com `pr` aprova o pull request de outra pessoa; pr_merge com `pr` mescla pelo método padrão do repositório dela (leia com `pr` antes: só mescla um pronto, sem rascunho nem conflito, e só se o último commit ainda for o lido). pr_body, pr_comment, pr_approve e pr_merge escrevem no GitHub em nome da pessoa: só a pedido dela; o resultado aparece em status. O token nunca passa por aqui: a pessoa cola em Ajustes › Integrações e ele fica no cofre do sistema. `integration` spotify (sem conta e sem chave: o app do Spotify aberto neste computador; no Linux, também o Spotifast) e, só no Linux, `integration` soloist (o receptor do Spotify Connect, aberto com a API local -w ou pelo Spotifast), com um só switch: on e off de qualquer um ligam e desligam os dois; a ilha mostra o que estiver tocando: status diz o que toca (de onde, o tempo, embaralhar, repetir, volume, se é curtida, a conta); on e off; playpause, next e previous tocam ou pausam e pulam a faixa; shuffle (`value` on/off), repeat (`value` off, context ou track), volume (`value` 0 a 100) e seek (`value` em segundos ou 1:23) mudam o player que toca; queue lista o que vem a seguir; play toca `uri` (spotify:track:…, spotify:playlist:…, spotify:album:…; `value` liked para as Músicas curtidas) ou o primeiro achado de `query` (`kind` playlist para a primeira playlist); enqueue põe na fila `uri` de uma música ou o primeiro achado de `query`; like e unlike põem ou tiram a música que toca (ou `uri`) das Músicas curtidas; search busca músicas e playlists por `query`; playlists lista as playlists da pessoa; liked as últimas Músicas curtidas; songs lista as músicas de uma playlist (`uri` a playlist ou `value` liked; com `value` um número, a partir dali, 50 por vez); play_in toca a música `uri` dentro da playlist `value` (spotify:playlist:… ou liked), e a lista segue depois dela, como um clique numa música da playlist aberta na ilha; devices lista os aparelhos do Spotify e device (`value` o nome ou o id) passa a música para um deles; dance_on e dance_off ligam e desligam \"A Luna dança com a música\" (na ilha, ela dança no ritmo do que toca: ouve o som do computador só para achar a batida, nada é gravado nem enviado; no macOS balança no ritmo do relógio) e dance diz se está ligado e o passo de agora. Fila de um player que não é o Soloist, busca, playlists, curtidas, coração e aparelhos precisam da conta do Spotify conectada: client_id (`value` o Client ID do app da pessoa no painel do Spotify) guarda o Client ID, connect abre o navegador no login do Spotify (a pessoa autoriza lá), disconnect desconecta e account diz como está; o token nunca passa por aqui. O Configurar do soloist (Linux, sem sudo): setup diz os 5 passos (baixar, chave, nome, salvar e ligar com o computador, escolher no celular), cada um feito, agora ou a fazer; update (ou install) baixa a versão nova do Spotify (cada uma vale 90 dias) e religa o serviço; enable liga o soloist.service do usuário com a chave já salva; start e stop ligam e param o serviço. A chave do Soloist nunca passa por aqui (key só responde isso): a pessoa cola em Ajustes › Integrações › Spotify › Configurar o Soloist. ";
const AFTER_HERMES: &str = " Sem `integration`, status resume todas.";

#[cfg(test)]
mod tests {
    #[test]
    fn the_integrations_tool_tells_hermes_as_it_is() {
        // in the tests Hermes is always available: the tool says how to use it, not that it is off
        let description = super::integrations_description();

        assert!(description.contains("install põe o plugin") && !description.contains("desativado por enquanto"));
        assert!(description.contains("`integration` github") && description.ends_with("status resume todas."));
    }
}
