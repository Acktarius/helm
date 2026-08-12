import ts from "typescript";

function parse(name: string, source: string, kind: ts.ScriptKind) { return ts.createSourceFile(name, source, ts.ScriptTarget.Latest, true, kind); }
function nodes(root: ts.Node): ts.Node[] { const out: ts.Node[] = []; const visit = (n: ts.Node) => { out.push(n); ts.forEachChild(n, visit); }; visit(root); return out; }
function compact(value: string): string { return value.replace(/\s+/g, ""); }
function topLevelFunction(tree: ts.SourceFile, name: string): ts.FunctionDeclaration | undefined {
  return tree.statements.find((statement): statement is ts.FunctionDeclaration =>
    ts.isFunctionDeclaration(statement) && statement.name?.text === name);
}
function directFunction(parent: ts.FunctionDeclaration, name: string): ts.FunctionDeclaration | undefined {
  return parent.body?.statements.find((statement): statement is ts.FunctionDeclaration =>
    ts.isFunctionDeclaration(statement) && statement.name?.text === name);
}
function callableBody(tree: ts.SourceFile, name: string): string {
  return topLevelFunction(tree, name)?.body?.getText(tree) ?? "";
}
function returnedMethodBody(tree: ts.SourceFile, owner: string, name: string): string {
  const root = topLevelFunction(tree, owner);
  if (root == null) return "";
  const returns = nodes(root).filter((node): node is ts.ReturnStatement => ts.isReturnStatement(node));
  for (const statement of returns) {
    if (statement.expression == null || !ts.isObjectLiteralExpression(statement.expression)) continue;
    const method = statement.expression.properties.find((property): property is ts.MethodDeclaration =>
      ts.isMethodDeclaration(property) && property.name.getText(tree) === name);
    if (method != null) return method.body?.getText(tree) ?? "";
  }
  return "";
}
function directEffects(tree: ts.SourceFile, owner: ts.FunctionDeclaration): string[] {
  return (owner.body?.statements ?? []).flatMap((statement) => {
    if (!ts.isExpressionStatement(statement) || !ts.isCallExpression(statement.expression)
      || statement.expression.expression.getText(tree) !== "createEffect") return [];
    return [compact(statement.getText(tree))];
  });
}
function attr(tree: ts.SourceFile, element: ts.JsxOpeningLikeElement, name: string): string | undefined {
  return element.attributes.properties.find((item): item is ts.JsxAttribute => ts.isJsxAttribute(item) && item.name.getText(tree) === name)?.initializer?.getText(tree);
}
function openingElements(tree: ts.SourceFile, root: ts.Node = tree): ts.JsxOpeningLikeElement[] {
  return nodes(root).filter((node): node is ts.JsxOpeningLikeElement => ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node));
}
function unwrapHarmlessExpression(expression: ts.Expression): ts.Expression {
  let current = expression;
  while (ts.isParenthesizedExpression(current) || ts.isAsExpression(current)
    || ts.isTypeAssertionExpression(current) || ts.isNonNullExpression(current)
    || ts.isSatisfiesExpression(current)) {
    current = current.expression;
  }
  return current;
}
function directJsxElements(parent: ts.JsxElement): ts.JsxElement[] {
  return parent.children.filter((child): child is ts.JsxElement => ts.isJsxElement(child));
}
function soleArrowChild(parent: ts.JsxElement): ts.ArrowFunction | undefined {
  const arrows = parent.children.flatMap((child) =>
    ts.isJsxExpression(child) && child.expression != null
      && ts.isArrowFunction(unwrapHarmlessExpression(child.expression))
      ? [unwrapHarmlessExpression(child.expression) as ts.ArrowFunction]
      : []);
  return arrows.length === 1 ? arrows[0] : undefined;
}
function soleDirectReturn(block: ts.Block): ts.Expression | undefined {
  const returns = block.statements.filter((statement): statement is ts.ReturnStatement => ts.isReturnStatement(statement));
  return returns.length === 1 ? returns[0]!.expression : undefined;
}
function arrowReturnedExpression(arrow: ts.ArrowFunction): ts.Expression | undefined {
  return ts.isBlock(arrow.body) ? soleDirectReturn(arrow.body) : arrow.body;
}

/** AST audit pinned to the live JSX targets and production controller/orchestrator methods. */
export function auditFilePanelChromeWiring(panelSource: string, orchestratorSource: string, controllerSource: string): string[] {
  const issues: string[] = [];
  const panel = parse("FilePanel.tsx", panelSource, ts.ScriptKind.TSX);
  const orchestrator = parse("filePanelSortOrchestrator.ts", orchestratorSource, ts.ScriptKind.TS);
  const controller = parse("paneChromeController.ts", controllerSource, ts.ScriptKind.TS);
  const livePanel = topLevelFunction(panel, "FilePanel");
  if (livePanel == null) return ["FilePanel must remain a live top-level function"];
  const directStatements: readonly ts.Statement[] = livePanel.body?.statements ?? [];
  const liveReturns = directStatements.filter((statement): statement is ts.ReturnStatement => ts.isReturnStatement(statement));
  if (liveReturns.length !== 1 || liveReturns[0]!.expression == null) return ["FilePanel must have one direct live JSX return"];
  const liveOpenings = openingElements(panel, liveReturns[0]!.expression);

  const liveRootExpression = unwrapHarmlessExpression(liveReturns[0]!.expression);
  const liveRoot = ts.isJsxElement(liveRootExpression)
    && liveRootExpression.openingElement.tagName.getText(panel) === "div"
    && attr(panel, liveRootExpression.openingElement, "class") === '"panel"'
    ? liveRootExpression
    : undefined;
  const chromeShows = liveRoot == null ? [] : directJsxElements(liveRoot).filter((element) =>
    element.openingElement.tagName.getText(panel) === "Show"
      && compact(attr(panel, element.openingElement, "when") ?? "") === "{chrome()}");
  const chromeCallback = chromeShows.length === 1 ? soleArrowChild(chromeShows[0]!) : undefined;
  const chromeReturn = chromeCallback == null ? undefined : arrowReturnedExpression(chromeCallback);
  const chromeExpression = chromeReturn == null ? undefined : unwrapHarmlessExpression(chromeReturn);
  const panelChrome = chromeExpression != null && ts.isJsxElement(chromeExpression)
    && chromeExpression.openingElement.tagName.getText(panel) === "div"
    && attr(panel, chromeExpression.openingElement, "class") === '"panel__chrome"'
    ? chromeExpression
    : undefined;
  const breadcrumbNavs = panelChrome == null ? [] : directJsxElements(panelChrome).filter((element) =>
    element.openingElement.tagName.getText(panel) === "nav"
      && attr(panel, element.openingElement, "class") === '"panel__breadcrumbs"');
  const breadcrumbNav = breadcrumbNavs.length === 1 ? breadcrumbNavs[0] : undefined;
  const breadcrumbFors = breadcrumbNav == null ? [] : directJsxElements(breadcrumbNav).filter((element) =>
    element.openingElement.tagName.getText(panel) === "For"
      && compact(attr(panel, element.openingElement, "each") ?? "") === "{snapshot().breadcrumbs}");
  const breadcrumbFor = breadcrumbFors.length === 1 ? breadcrumbFors[0] : undefined;
  const breadcrumbCallback = breadcrumbFor == null ? undefined : soleArrowChild(breadcrumbFor);
  const breadcrumbReturn = breadcrumbCallback == null ? undefined : arrowReturnedExpression(breadcrumbCallback);
  const breadcrumbBody = breadcrumbReturn == null ? undefined : unwrapHarmlessExpression(breadcrumbReturn);
  const breadcrumb = breadcrumbBody != null && ts.isJsxElement(breadcrumbBody)
    && breadcrumbBody.openingElement.tagName.getText(panel) === "button"
    && attr(panel, breadcrumbBody.openingElement, "data-testid")?.includes("paneBreadcrumbTestId")
    ? breadcrumbBody.openingElement
    : undefined;
  if (breadcrumb == null || compact(attr(panel, breadcrumb, "data-target") ?? "") !== "{crumb.target}"
    || compact(attr(panel, breadcrumb, "onClick") ?? "") !== "{()=>voidnavigateBreadcrumb(crumb.target)}") {
    issues.push("live breadcrumb For button must echo the typed crumb target to navigate");
  }
  const exactCurrent = '{index()===snapshot().breadcrumbs.length-1?"location":undefined}';
  if (breadcrumb == null || compact(attr(panel, breadcrumb, "aria-current") ?? "") !== exactCurrent) {
    issues.push("live final breadcrumb button must own aria-current location");
  }

  const providerSvg = liveOpenings.find((element) => attr(panel, element, "class") === '"panel__provider-icon"');
  const providerRoot = providerSvg?.parent;
  const providerText = providerRoot?.getText(panel) ?? "";
  if (!providerText.includes("providerGlyph(snapshot().provider_kind).paths") || !providerText.includes("<path d={path}")) {
    issues.push("provider SVG must render the live kind-specific glyph geometry");
  }

  const locationButton = liveOpenings.find((element) => attr(panel, element, "data-testid")?.includes("paneLocationTestId"));
  if (locationButton == null || compact(attr(panel, locationButton, "onClick") ?? "") !== "{()=>voidactivateLocation(item)}") {
    issues.push("location item button must activate its exact composed item");
  }
  if (!compact(directFunction(livePanel, "navigateBreadcrumb")?.body?.getText(panel) ?? "").includes("sortOrchestrator.navigate(target,request)")) issues.push("breadcrumb handler must use production orchestrator");
  if (!compact(directFunction(livePanel, "activateLocation")?.body?.getText(panel) ?? "").includes("sortOrchestrator.activateLocation(item,request)")) issues.push("location handler must use production orchestrator");

  const localWindow = compact(directFunction(livePanel, "fetchWindow")?.body?.getText(panel) ?? "");
  const localRoutes = [...localWindow.matchAll(/sortOrchestrator\.(\w+)\(/g)].map((match) => match[1]);
  if (localRoutes.length !== 1 || localRoutes[0] !== "fetchWindow"
    || !localWindow.includes("sortOrchestrator.fetchWindow(windowFor(viewport,listingTotal()))")) {
    issues.push("live local fetchWindow must call only sortOrchestrator.fetchWindow");
  }
  const scrollers = liveOpenings.filter((element) => attr(panel, element, "data-testid")?.includes("paneRowsTestId"));
  const scroller = scrollers.length === 1 ? scrollers[0] : undefined;
  if (compact(attr(panel, scroller!, "onScroll") ?? "") !== "{()=>voidfetchWindow()}") {
    issues.push("live row scroll must delegate to local fetchWindow");
  }
  const effects = directEffects(panel, livePanel);
  const tabEffects = effects.filter((effect) => effect.includes("props.tab"));
  const tabEffect = tabEffects.length === 1 ? tabEffects[0] : undefined;
  if (tabEffect == null || !tabEffect.includes("sortOrchestrator.initial(windowFor(currentViewport(),props.total))")
    || /sortOrchestrator\.(fetch|fetchWindow|refreshLocations)\(/.test(tabEffect)) issues.push("tab effect must use initial only");
  const revisionEffects = effects.filter((effect) => effect.includes("props.revision"));
  const revisionEffect = revisionEffects.length === 1 ? revisionEffects[0] : undefined;
  if (revisionEffect !== "createEffect(on(()=>[props.revision,props.total],()=>voidfetchWindow(true),{defer:true}));") {
    issues.push("direct revision and streaming total effect must depend on exactly revision plus total and use local fetchWindow only");
  }
  const locationsEffects = effects.filter((effect) => effect.includes("props.locationRevision"));
  const locationsEffect = locationsEffects.length === 1 ? locationsEffects[0] : undefined;
  if (locationsEffect == null || !locationsEffect.includes("sortOrchestrator.refreshLocations()")
    || /sortOrchestrator\.(initial|fetch|fetchWindow)\(/.test(locationsEffect)) issues.push("location revision must refresh locations only");
  const cursorEffects = effects.filter((effect) => effect.includes("window_()?.cursor_index"));
  const cursorEffect = cursorEffects.length === 1 ? cursorEffects[0] : undefined;
  if (cursorEffect == null || !cursorEffect.includes("voidfetchWindow()") || cursorEffect.includes("sortOrchestrator.")) {
    issues.push("cursor reveal must delegate to local fetchWindow only");
  }

  const panelBody = compact(livePanel.body?.getText(panel) ?? "");
  const publishLocations = nodes(livePanel).filter((node): node is ts.PropertyAssignment =>
    ts.isPropertyAssignment(node) && node.name.getText(panel) === "publishLocations");
  const registryClears = nodes(livePanel).filter((node): node is ts.CallExpression =>
    ts.isCallExpression(node)
      && ts.isIdentifier(unwrapHarmlessExpression(node.expression))
      && (unwrapHarmlessExpression(node.expression) as ts.Identifier).text === "setRegistryFailure"
      && node.arguments.length === 1
      && compact(node.arguments[0]!.getText(panel)) === "null");
  const soleClearIsInPublishLocations = publishLocations.length === 1 && registryClears.length === 1
    && registryClears[0]!.pos >= publishLocations[0]!.initializer.pos
    && registryClears[0]!.end <= publishLocations[0]!.initializer.end;
  if (!panelBody.includes("const[registryFailure,setRegistryFailure]=createSignal<string|null>(null)")
    || !panelBody.includes("failLocations:setRegistryFailure") || !soleClearIsInPublishLocations) {
    issues.push("registry errors must have their own lane and only successful publishLocations may clear it");
  }
  const registryAlerts = liveOpenings.filter((element) => attr(panel, element, "data-testid")?.includes("locations-error"));
  const registryAlert = registryAlerts.length === 1 ? registryAlerts[0] : undefined;
  const registryText = registryAlert?.parent?.getText(panel) ?? "";
  const retryButtons = registryAlert == null ? [] : openingElements(panel, registryAlert.parent).filter((element) =>
    element.tagName.getText(panel) === "button" && attr(panel, element, "data-testid")?.includes("paneLocationRetryTestId"));
  const retryButton = retryButtons.length === 1 ? retryButtons[0] : undefined;
  if (registryAlert == null || attr(panel, registryAlert, "role") !== '"alert"'
    || !registryText.includes("Unable to refresh {paneLabel()} locations:")
    || !registryText.includes("Listing remains available.") || registryText.includes("Retry the location action")
    || compact(attr(panel, retryButton!, "aria-label") ?? "") !== "{`Retry${paneLabel()}locations`}"
    || compact(attr(panel, retryButton!, "onClick") ?? "") !== "{()=>voidsortOrchestrator.refreshLocations()}") {
    issues.push("pane registry failure must render a durable pane-labelled native retry button on the registry-only route");
  }

  const navigation = compact(callableBody(controller, "navigatePaneBreadcrumb"));
  if (!navigation.includes("{Navigate:{path:target}}") || navigation.includes("split(")) issues.push("navigation must preserve the typed target without parsing");
  const activation = compact(callableBody(controller, "activatePaneLocation"));
  if (!activation.includes('if(item.action==="none")returnPromise.resolve("stale")')
    || !activation.includes('{Execute:{id:"locations.open",args:{id:item.locationIdForOpen,pane}}}')
    || !activation.includes('{Execute:{id:"connections.connect",args:{nickname:item.nickname,pane}}}')
    || activation.includes("password") || activation.includes('pane:"')) {
    issues.push("location action must use connected no-op and exact pane/id/nickname secret-free builders");
  }

  const hotPath = compact(returnedMethodBody(orchestrator, "createFilePanelSortOrchestrator", "fetchWindow"));
  if (!hotPath.includes("fetchPanelWindow(options.queryCore,tab,request)")
    || hotPath.includes("fetchPanelProjection") || hotPath.includes("fetchLocationStrip") || hotPath.includes("options.queryCore(")) {
    issues.push("production scroll method must delegate only to the one-window loader");
  }
  const action = compact(returnedMethodBody(orchestrator, "createFilePanelSortOrchestrator", "activateLocation"));
  if (!action.includes('constcommandId=item.action==="open"?"locations.open":"connections.connect"')
    || !action.includes("if(options.locationMutated)options.locationMutated(commandId);elseawaitrefreshLocations(options.tab())")) {
    issues.push("successful open/connect must trigger the gated registry refresh route");
  }
  return issues;
}
