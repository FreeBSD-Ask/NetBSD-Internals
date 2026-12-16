# $NetBSD: Makefile,v 1.8 2020/06/21 17:46:57 rillig Exp $

# Do not use Tidy
NO_TIDY= YES

DOC=		netbsd-internals
FORMATS=	html-split html ascii ps pdf

SRCS+=	ap-ack.xml
SRCS+=	ap-biblio.xml
SRCS+=	chap-file-system.xml
SRCS+=	chap-processes.xml
SRCS+=	chap-memory.xml
SRCS+=	chap-networking-core.xml
SRCS+=	chap-networking-services.xml
SRCS+=	netbsd-internals.xml
SRCS+=	preface.xml

SRCS+=	chapters.ent

# Reuse stuff from The NetBSD Guide.
CATALOGS+=		../../guide/en/share/catalog
DSSSL?=			../../guide/en/share/default.dsl
XSLT_LOCAL_SINGLE?=	../../guide/en/share/default-html.xsl
XSLT_LOCAL_SPLIT?=	../../guide/en/share/default-html-chunk.xsl

# Make deeper TOC:
XSL_DBX_WITH_TOC_SECTION_DEPTH?= 1

install-doc:
	cp netbsd-internals.pdf ../download/netbsd-internals-en.pdf
	cp netbsd-internals.ps ../download/netbsd-internals-en.ps
	cp netbsd-internals.txt ../download/netbsd-internals-en.txt
	rm -f ../download/netbsd-internals-en.pdf.gz
	rm -f ../download/netbsd-internals-en.ps.gz
	gzip -v9 ../download/netbsd-internals-en.pdf
	gzip -v9 ../download/netbsd-internals-en.ps

CLEANFILES+= default.xml netbsd-internals.dvi netbsd-internals.out \
	netbsd-internals.pdf netbsd-internals.ps netbsd-internals.tex \
	netbsd-internals.tmp.html netbsd-internals.txt

.include "../../../share/mk/doc.docbook.mk"
