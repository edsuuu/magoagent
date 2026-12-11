use super::*;

pub(crate) fn tools() -> Value {
    let elements = json!({ "type": "array", "items": { "type": "object" } });
    let ids = json!({ "type": "array", "items": { "type": "string" } });
    let agent_name = json!({ "type": "string", "description": "o nome do agente, como list_agents mostra" });
    let tree_name = json!({ "type": "string", "description": "o nome da Árvore de Arquivos, como list_agents mostra; opcional com uma só ligada a você" });

    // its own value: the list is past what one `json!` expands
    let recruit = json!({
        "name": { "type": "string", "description": "o nome do agente, como você e a pessoa vão chamá-lo (ex.: Aurora); sem isto o app escolhe um nome livre" },
        "command": { "type": "string", "description": "o agente e a tarefa; padrão claude (ex.: codex, ou claude \"revise o diff\")" },
        "model": { "type": "string", "description": "o modelo que você escolhe para a tarefa: haiku (simples e rápido), sonnet (o dia a dia) ou opus (o difícil e longo); no Codex, um modelo da lista dele (ex.: gpt-5-codex); sem isto vale o de Ajustes" },
        "effort": { "type": "string", "enum": ["low", "medium", "high", "xhigh", "max"], "description": "o esforço que você escolhe para a tarefa: low, medium, high, xhigh ou max" },
        "worktree": { "type": "boolean", "description": "true: num git worktree próprio, num ramo dele" },
        "mode": { "type": "string", "enum": ["terminal", "chat"], "description": "só quando a pessoa pedir com essas palavras (\"em terminal\", \"em chat\"); sem isto vale o ajuste Invocação dos agentes, o que ela escolheu: não passe por conta própria. terminal: Claude Code completo num terminal; chat: conversa leve num chat do app" },
    });

    json!([
        {
            "name": "get_scene",
            "description": "Lista os elementos do desenho atual (id, tipo, posição, tamanho, cores, texto, vínculos de setas, link para arquivo) e a área ocupada.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "add_elements",
            "description": "Adiciona elementos (objetos JSON com type, x, y, width, height, cores, text, points). Extras: `label: {text, fontSize?}` em formas e setas; \
                `start: {id}` / `end: {id}` em setas para ligá-las a formas (os pontos são calculados sozinhos); `link` em formas, textos e notas \
                (um arquivo, com a linha: \"/projeto/src/x.rs:120\") põe no desenho uma marca que abre o arquivo na Árvore de Arquivos. \
                Um terminal, navegador ou árvore de arquivos que você abre aqui (type terminal, portal, filetree) já nasce ligado a você \
                por uma corda (ao seu terminal ou ao seu cartão de chat): list_agents o mostra e read_terminal lê a tela do terminal; \
                posto em cima de outra janela ou nota, ele vai para o lugar livre mais perto de você. \
                Para rodar testes ou uma API e acompanhar, prefira create_terminal. Devolve os ids criados (e em `linked` os ligados a você).",
            "inputSchema": { "type": "object", "properties": { "elements": elements }, "required": ["elements"] },
        },
        {
            "name": "update_elements",
            "description": "Altera elementos existentes: cada item tem `id` mais os campos a trocar (x, y, width, height, text, \
                strokeColor, backgroundColor, angle, start/end, link (null tira)...). Setas ligadas acompanham as formas movidas. Também move \
                e redimensiona janelas (terminais, navegadores e árvores de arquivos) por x, y, width e height, sem mexer no que rodam.",
            "inputSchema": { "type": "object", "properties": { "elements": elements }, "required": ["elements"] },
        },
        {
            "name": "delete_elements",
            "description": "Apaga elementos pelos ids.",
            "inputSchema": { "type": "object", "properties": { "ids": ids }, "required": ["ids"] },
        },
        {
            "name": "clear_canvas",
            "description": "Apaga todo o desenho.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "view",
            "description": "Renderiza o desenho (ou só os ids informados) como PNG para você ver como ficou.",
            "inputSchema": { "type": "object", "properties": {
                "ids": ids,
                "scale": { "type": "number", "description": "1 a 3 (padrão 1)" },
            } },
        },
        {
            "name": "save_file",
            "description": "Salva o desenho em um arquivo: .mago (formato do MagoAgent), .png ou .svg.",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] },
        },
        {
            "name": "open_file",
            "description": "Substitui o desenho atual pelo conteúdo de um arquivo .mago.",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] },
        },
        {
            "name": "set_background",
            "description": "Muda a cor de fundo da tela (hex, ex.: #ffffff).",
            "inputSchema": { "type": "object", "properties": { "color": { "type": "string" } }, "required": ["color"] },
        },
        {
            "name": "show_app",
            "description": "Abre o app MagoAgent para o usuário ver o desenho ao vivo.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "show_screen",
            "description": "Mostra à pessoa uma tela do MagoAgent: canvas (o quadro com os agentes trabalhando), chat, tree (a primeira Árvore de Arquivos), settings (os Ajustes), palette (a paleta de comandos) ou floors (a visão dos andares).",
            "inputSchema": { "type": "object", "properties": { "screen": { "type": "string", "enum": ["canvas", "chat", "tree", "settings", "palette", "floors"] } }, "required": ["screen"] },
        },
        {
            "name": "focus_canvas",
            "description": "Mostra o canvas à pessoa centralizado no que ela quer ver: `at` são ids ou nomes (de terminais, navegadores, árvores de arquivos ou textos), separados por vírgula; vazio é o desenho todo. O zoom se ajusta para caber, ou use `zoom` (1 = 100%, 0.1 a 4). Com uma Árvore de Arquivos ampliada, `at` com o nome ou id dela e `zoom` mudam o zoom dela (0.5 a 3), como Ctrl + roda sobre ela.",
            "inputSchema": { "type": "object", "properties": {
                "at": { "type": "string" },
                "zoom": { "type": "number" },
            } },
        },
        {
            "name": "set_folder",
            "description": "Muda a pasta de trabalho da conversa atual para `path`: a mesma conversa, com todo o contexto, passa a rodar lá (se você pedir no meio de uma resposta, a troca vale a partir da próxima mensagem), e o cartão dela vai para o espaço dessa pasta.",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] },
        },
        {
            "name": "screenshot",
            "description": "Um print da janela do MagoAgent como ela está agora (imagem), para ver e descrever à pessoa.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "review",
            "description": "Abre na Árvore de Arquivos da pasta `path` (a da conversa, se vazio), ampliada, o painel Alterações com os arquivos mudados, para a pessoa revisar com você e pedir ajustes (aplique-os nos arquivos).",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } } },
        },
        {
            "name": "remember",
            "description": "Guarda uma coisa aprendida sobre a pessoa e o jeito dela de trabalhar; entra nas próximas conversas. Uma frase curta.",
            "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] },
        },
        {
            "name": "list_agents",
            "description": "Lista os agentes (terminais e chats do canvas), notas e navegadores ligados a você por uma seta, com o estado \
                de cada agente (trabalhando, parado, encerrado; um chat é a Luna e diz que é chat). Fora de um terminal do MagoAgent, ou de um \
                chat ainda sem corda, lista todos. De um chat, mostra também o que ele alcança nos espaços fora da tela, cada um sob o nome do espaço.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "ask_agent",
            "description": "Manda um prompt a um agente conectado (outro terminal do canvas, ou um chat), espera ele terminar e devolve a \
                tela dele (de um chat, a resposta; a pergunta entra na conversa dele com o seu nome e, se ele estiver ocupado, espera na \
                fila; a um terminal ocupado ela é entregue quando ele ficar livre: se o `timeout` passar antes, ela fica na fila dele e a resposta chega ao seu chat sozinha quando ele terminar a vez). De um chat, alcança também os \
                agentes dos espaços fora da tela. Se o tempo acabar antes, acompanhe com read_terminal; não reenvie o prompt. `raw: true` envia \
                teclas cruas (\\n Enter, \\t Tab, \\e Esc, \\x03 Ctrl+C) para menus e comandos de shell (só a terminais).",
            "inputSchema": { "type": "object", "properties": {
                "name": agent_name,
                "prompt": { "type": "string" },
                "raw": { "type": "boolean" },
                "timeout": { "type": "number", "description": "segundos de espera (padrão 50)" },
            }, "required": ["name", "prompt"] },
        },
        {
            "name": "read_terminal",
            "description": "Lê a tela atual de um agente ou terminal conectado (de um chat, o fim da conversa), sem mandar nada. Os terminais \
                que você abre (create_terminal, add_elements) ficam conectados a você: é por aqui que você acompanha os testes ou a API que rodam neles.",
            "inputSchema": { "type": "object", "properties": { "name": agent_name }, "required": ["name"] },
        },
        {
            "name": "read_note",
            "description": "Lê uma nota adesiva conectada (markdown). O nome de uma nota é a primeira linha dela.",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] },
        },
        {
            "name": "write_note",
            "description": "Troca o texto de uma nota conectada. Mudar a primeira linha muda o nome da nota.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" },
                "text": { "type": "string" },
            }, "required": ["name", "text"] },
        },
        {
            "name": "portal_navigate",
            "description": "Abre um endereço num navegador (página web do canvas) conectado a você.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "description": "o nome do navegador, como list_agents mostra" },
                "url": { "type": "string" },
            }, "required": ["name", "url"] },
        },
        {
            "name": "portal_read",
            "description": "Lê o texto visível da página de um navegador conectado.",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] },
        },
        {
            "name": "portal_console",
            "description": "Lê as últimas mensagens e erros do console da página de um navegador conectado. Pode filtrar por nível e limpar as entradas depois da leitura.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" },
                "level": { "type": "string", "enum": ["error", "warn", "info", "log", "debug"] },
                "clear": { "type": "boolean" }
            }, "required": ["name"] },
        },
        {
            "name": "portal_screenshot",
            "description": "Tira uma imagem do que a página de um navegador conectado mostra agora, para você ver o resultado de verdade (layout, cores, o que apareceu). O navegador precisa estar na tela. No Windows, no macOS e no Linux (no Linux só no X11).",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] },
        },
        {
            "name": "portal_click",
            "description": "Clica num elemento da página de um navegador conectado. Seu cursor, com seu nome, aparece na \
                página e desliza até o elemento antes do clique, para quem estiver olhando acompanhar.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" },
                "selector": { "type": "string", "description": "seletor CSS do elemento, ex.: button[type=submit]" },
            }, "required": ["name", "selector"] },
        },
        {
            "name": "portal_fill",
            "description": "Digita um texto num campo da página de um navegador conectado, com seu cursor indo até ele.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" },
                "selector": { "type": "string" },
                "text": { "type": "string" },
            }, "required": ["name", "selector", "text"] },
        },
        {
            "name": "portal_eval",
            "description": "Roda JavaScript na página de um navegador conectado e devolve o resultado (JSON). O valor de uma Promise não é esperado; para esperar algo, use portal_wait. Útil para \
                clicar (document.querySelector(...).click()), preencher campos ou ler partes da página.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" },
                "script": { "type": "string" },
            }, "required": ["name", "script"] },
        },
        {
            "name": "portal_wait",
            "description": "Espera até um seletor CSS existir e estar visível na página do navegador, ou informa que o prazo acabou.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" }, "selector": { "type": "string" },
                "timeout_ms": { "type": "integer", "description": "prazo em milissegundos (padrão 5000, máximo 30000)" }
            }, "required": ["name", "selector"] },
        },
        {
            "name": "portal_history",
            "description": "Volta, avança ou recarrega a página atual do navegador.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" }, "action": { "type": "string", "enum": ["back", "forward", "reload"] }
            }, "required": ["name", "action"] },
        },
        {
            "name": "portal_scroll",
            "description": "Rola a página do navegador pelos pixels informados em dy ou traz um elemento CSS à vista usando selector.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" }, "selector": { "type": "string" }, "dy": { "type": "integer" }
            }, "required": ["name"] },
        },
        {
            "name": "create_note",
            "description": "Cria uma nota adesiva ligada ao seu terminal (só de dentro de um terminal do MagoAgent).",
            "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] },
        },
        {
            "name": "recruit_agent",
            "description": "Cria um agente novo abaixo do seu (com o lugar tomado, no lugar livre mais perto de você), na mesma pasta, já ligado a você: \
                um chat do app ou um terminal com o Claude Code, como a pessoa escolheu em Ajustes › Agentes › Invocação dos agentes. Ele ganha \
                um nome (o seu name, ou um livre que o app escolhe; a resposta diz qual, o modelo, o esforço e, com mais de um espaço, em qual ele nasceu: sempre o que está na tela): chame-o sempre por esse nome e fale com ele \n                com ask_agent. Só a Luna (o Maestro) recruta, de dentro de um terminal ou chat do MagoAgent: um agente recrutado não recruta outro. \n                Escolha sempre model e effort à altura da tarefa e diga à pessoa o que escolheu. \
                Com worktree true ele trabalha num ambiente próprio: um git worktree do seu repositório, num ramo dele, para \
                dois agentes mexerem no mesmo código sem se atropelar (a resposta diz a pasta e o ramo; nada é juntado nem apagado sozinho).",
            "inputSchema": { "type": "object", "properties": recruit },
        },
        {
            "name": "create_portal",
            "description": "Abre um navegador (página web) à direita do seu terminal (com o lugar tomado, no lugar livre mais perto de você), já ligado a você. Só de dentro de um terminal do MagoAgent.",
            "inputSchema": { "type": "object", "properties": {
                "url": { "type": "string" },
                "name": { "type": "string", "description": "opcional; padrão o domínio" },
            }, "required": ["url"] },
        },
        {
            "name": "connect",
            "description": "Liga duas coisas do canvas com uma corda (agentes, chats, notas, navegadores), pelo nome. Só com `a`, liga \
                você a `a`. O que está ligado se alcança: ask_agent, notas, navegadores. disconnect corta a corda.",
            "inputSchema": { "type": "object", "properties": {
                "a": { "type": "string" },
                "b": { "type": "string" },
            }, "required": ["a"] },
        },
        {
            "name": "ask_person",
            "description": "Uso interno do app: o Claude Code de um chat do MagoAgent passa por aqui o que precisa da pessoa (as perguntas do \
                AskUserQuestion e as permissões), e o chat mostra as opções. Não chame diretamente.",
            "inputSchema": { "type": "object", "properties": {
                "tool_name": { "type": "string" },
                "input": { "type": "object" },
                "tool_use_id": { "type": "string" },
            }, "required": ["tool_name", "input"] },
        },
        {
            "name": "notify",
            "description": "Avisa a pessoa com o seu nome: um aviso no app e uma notificação do sistema (no Windows, o ícone do app pisca na barra de tarefas).",
            "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] },
        },
        {
            "name": "ide_open",
            "description": "Abre, na árvore de arquivos do canvas ligada a você (no painel de editor dela), uma pasta (ela se expande na árvore) ou um arquivo (ele aparece \
                no painel ao lado da árvore, rolado até `line` e com a linha destacada), para a pessoa acompanhar o que \
                você está vendo. `path` é relativo à pasta do projeto.",
            "inputSchema": { "type": "object", "properties": {
                "tree": tree_name,
                "path": { "type": "string" },
                "line": { "type": "number", "description": "linha a mostrar, a partir de 1" },
            }, "required": ["path"] },
        },
        {
            "name": "ide_search",
            "description": "Procura um texto (sem diferenciar maiúsculas) nos arquivos do projeto de uma árvore de arquivos ligada a você e \
                devolve até 200 linhas como caminho:linha: texto (pastas excluídas, como node_modules e vendor, ficam de fora). A árvore mostra a busca na tela (Localizar nos Arquivos); abra o que interessar com ide_open.",
            "inputSchema": { "type": "object", "properties": {
                "tree": tree_name,
                "query": { "type": "string" },
            }, "required": ["query"] },
        },
        {
            "name": "vault_list",
            "description": "As contas do cofre de senhas da pessoa (site, usuário e tipo de login), nunca a senha. Use para saber \
                com que conta ela entra num site.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "vault_accounts",
            "description": "As contas de um site no cofre. Com mais de uma, pergunte à pessoa qual usar antes de entrar.",
            "inputSchema": { "type": "object", "properties": {
                "site": { "type": "string", "description": "domínio ou nome do app, ex.: github.com" },
            }, "required": ["site"] },
        },
        {
            "name": "vault_fill",
            "description": "Digita a senha de uma conta do cofre no campo focado da página do navegador aberto nesse site, sem \
                mostrá-la a você: clique no campo de senha antes (portal_click) ou diga o seletor em `field`. Num login via \
                Google/Apple digita o e-mail; o resto segue pelo botão do provedor. Nunca peça a senha em texto.",
            "inputSchema": { "type": "object", "properties": {
                "site": { "type": "string", "description": "domínio ou nome do app, como vault_accounts mostra" },
                "user": { "type": "string", "description": "a conta, quando o site tem mais de uma" },
                "field": { "type": "string", "description": "seletor CSS do campo; vazio: o campo focado" },
            }, "required": ["site"] },
        },
    ])
    .as_array()
    .into_iter()
    .flatten()
    .cloned()
    .chain(super::app_tools::app_tools())
    .chain(note_tools())
    .collect()
}
