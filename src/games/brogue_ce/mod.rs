//! Brogue CE v1.14.1, upstream terminal frontend.
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
mod adapter {
    use crate::{games::{external,GameId},score::Outcome};
    use std::{io,path::Path};
    fn parse_scores(bytes:&[u8])->Option<(u64,u16,Outcome)>{
        let text=std::str::from_utf8(bytes).ok()?;
        let mut best=None;
        for line in text.lines(){
            let mut fields=line.splitn(3,'\t');
            let points=fields.next()?.parse::<u64>().ok()?;
            let date=fields.next()?.parse::<u64>().ok()?;
            let description=fields.next()?;
            if date==0{continue;}
            let depth=description.split_once(" on depth ").and_then(|(_,tail)|tail.split(|c:char|!c.is_ascii_digit()).next()).and_then(|d|d.parse::<u16>().ok()).unwrap_or(0);
            let outcome=if description.starts_with("Escaped")||description.starts_with("Mastered"){Outcome::Cleared}
                else if description.starts_with("Quit"){Outcome::Quit}else{Outcome::Dead};
            if best.as_ref().is_none_or(|(p,d,_)| (points,depth)>(*p,*d)){best=Some((points,depth,outcome));}
        }best
    }
    pub fn launch()->io::Result<()>{
        external::launch(external::Engine{game:GameId::BrogueCe,file:"brogue",version:"1.14.1-f2p1\n",minimum:(100,34),
            prepare:|_,_|Ok(()),
            configure:|cmd,root,_|{cmd.args(["-t","-n","--data-dir"]).arg(root);},
            score:|area:&Path|parse_scores(&external::bounded_read(&area.join("BrogueHighScores.txt"),65536)?)})
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        #[test]fn native_score(){let (p,d,o)=parse_scores(b"500\t123\tKilled by a rat on depth 5.\n0\t0\t(empty entry)\n").unwrap();assert_eq!((p,d,o.label()),(500,5,"dead"));}
        #[test]fn rejects_invalid(){assert!(parse_scores(b"999\t0\t(empty entry)\n").is_none());assert!(parse_scores(b"-1\t5\tbad\n").is_none());}
    }
}
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
pub use adapter::launch;
#[cfg(not(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64"))))]
pub fn launch()->std::io::Result<()>{Err(std::io::Error::new(std::io::ErrorKind::Unsupported,"Brogue CE requires Linux confinement"))}
