//! Angband 4.2.5 original curses frontend, private game directory.
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
mod adapter{
    use crate::{games::{external,GameId},score::Outcome};
    use std::{io,path::Path,fs,os::unix::fs::symlink};
    const IMMUTABLE:[&str;8]=["gamedata","customize","help","screens","fonts","tiles","sounds","icons"];
    fn prepare(root:&Path,area:&Path)->io::Result<()>{
        fs::create_dir(area.join("lib"))?;
        for dir in IMMUTABLE{symlink(root.join("lib").join(dir),area.join("lib").join(dir))?;}
        for dir in ["user","save","scores","panic","user/archive"]{fs::create_dir(area.join("lib").join(dir))?;}
        Ok(())
    }
    fn field(bytes:&[u8])->Option<&str>{
        let end=bytes.iter().position(|&b|b==0)?;
        std::str::from_utf8(&bytes[..end]).ok().map(str::trim)
    }
    fn parse_scores(data:&[u8])->Option<(u64,u16,Outcome)>{
        // score.h 4.2.5: fourteen ASCII arrays, sum 126 bytes (old comment says 128).
        const SIZE:usize=126;
        if data.is_empty()||data.len()%SIZE!=0||data.len()>100*SIZE{return None;}
        let mut best=None;
        for record in data.chunks_exact(SIZE){
            let version=field(&record[..8])?;
            if !version.starts_with("4.2.5"){return None;}
            let points=field(&record[8..18])?.parse::<u64>().ok()?;
            let depth=field(&record[90..94])?.parse::<u16>().ok()?;
            let how=field(&record[94..126])?;
            if how.is_empty()||depth>127{return None;}
            let outcome=match how{"Ripe Old Age"=>Outcome::Cleared,"Quitting"=>Outcome::Quit,_=>Outcome::Dead};
            if best.as_ref().is_none_or(|(p,d,_)|(points,depth)>(*p,*d)){best=Some((points,depth,outcome));}
        }best
    }
    pub fn launch()->io::Result<()>{
        external::launch(external::Engine{game:GameId::Angband,file:"angband",version:"4.2.5-f2p1\n",minimum:(80,24),
            prepare,configure:|cmd,root,_|{
                // Angband's compiled-in PRIVATE_USER_PATH can expand via getpwuid
                // to /Angband in the sandbox. Override every mutable directory
                // before -u sets the savefile name. All paths are relative to
                // the private session cwd established by external::launch.
                cmd.args(["-duser=lib/user","-dsave=lib/save","-dpanic=lib/panic",
                    "-dscores=lib/scores","-darchive=lib/user/archive",
                    "-n","-uPlayer","-mgcu","--","-n1"])
                    .env("LC_ALL","C.UTF-8").env("LOCPATH",root.join("locale"));
            },score:|area|parse_scores(&external::bounded_read(&area.join("lib/scores/scores.raw"),12600)?)})
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        #[test]fn native_score(){
            let mut row=[0;126];row[..5].copy_from_slice(b"4.2.5");row[8..13].copy_from_slice(b" 1234");
            row[90..92].copy_from_slice(b"12");row[94..106].copy_from_slice(b"Ripe Old Age");
            let(p,d,o)=parse_scores(&row).unwrap();assert_eq!((p,d,o.label()),(1234,12,"cleared"));
        }
        #[test]fn rejects_bad_records(){assert!(parse_scores(&[0;128]).is_none());assert!(parse_scores(&[0;126]).is_none());}
    }
}
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
pub use adapter::launch;
#[cfg(not(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64"))))]
pub fn launch()->std::io::Result<()>{Err(std::io::Error::new(std::io::ErrorKind::Unsupported,"Angband requires Linux confinement"))}
