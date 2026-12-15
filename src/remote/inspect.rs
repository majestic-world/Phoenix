use crate::{files::{self,Kind},repository::{self,Snapshot,Side,Change},document};
use anyhow::{Context,Result,ensure};
use serde_json::{Value,json};
use std::path::Path;

pub fn read(root:&Path,op:&str,data:&Value,dirty:bool)->Result<Value>{
    if op=="git"{return git(root,data)}
    let mut path=root.to_owned();
    let relative=data["path"].as_str().context("Caminho inválido.")?;
    if !relative.is_empty(){for name in relative.split('/'){
        ensure!(!name.eq_ignore_ascii_case(".git")&&files::invalid_name(name).is_none(),"Caminho fora do projeto.");
        path.push(name);
    }}
    if op=="file"{return document::web::preview(root,&path,dirty)}
    let guards=files::guard_folders(root,&path)?;
    let mut entries=Vec::new();
    files::for_each_child(guards.last().unwrap(),|name,kind|{
        if matches!(kind,Kind::File|Kind::Folder)&&!name.eq_ignore_ascii_case(".git")&&let Some(name)=name.to_str(){
            entries.push((kind!=Kind::Folder,name.to_owned()));
        }Ok(())
    })?;
    entries.sort_unstable();Ok(json!(entries))
}
fn side(change:&Change)->&'static str{match change.side{Side::Index=>"Preparadas",Side::Worktree=>"Alterações",Side::Branch(_)=>"Commitado na branch",Side::Commit{..}=>"Commit"}}
fn git(folder:&Path,data:&Value)->Result<Value>{
    let selected=data["sha"].as_str();let history=data["history"]==true||selected.is_some();
    let snapshot=Snapshot::load(folder,None,history).context("Sem repositório ou Git indisponível nesta pasta.")?;
    let commit=if let Some(sha)=selected{
        let c=snapshot.history.iter().find(|c|c.sha==sha).context("Commit não está mais no histórico.")?;
        Some(repository::commit_changes(&snapshot.root,c)?)
    }else{None};
    let changes=match &commit{Some(files)=>files.iter().collect::<Vec<_>>(),None=>snapshot.files.iter().chain(&snapshot.committed).collect()};
    if let Some(path)=data["path"].as_str(){
        let c=changes.iter().find(|c|c.path==path && data["side"]==side(c)).context("A comparação mudou. Atualize a lista.")?;
        let patch=repository::patch(&snapshot.root,c,None)?.context("Comparação indisponível.")?;
        let text=String::from_utf8(patch.bytes)?;
        ensure!(!text.lines().any(|l|l.starts_with("Binary files ")),"Arquivo binário sem comparação textual.");
        return Ok(json!({"text":text}))
    }
    let files=changes.into_iter().map(|c|json!({"path":c.path,"previous":c.previous,"side":side(c),"code":c.code,"added":c.stat.map(|s|s.added),"deleted":c.stat.map(|s|s.deleted)})).collect::<Vec<_>>();
    let commits=snapshot.history.iter().map(|c|json!({"sha":c.sha,"subject":c.subject})).collect::<Vec<_>>();
    Ok(json!({"branch":snapshot.branch,"files":files,"commits":commits}))
}
